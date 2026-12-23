#![windows_subsystem = "windows"]
mod cal;
mod update;
mod win;
use chrono::{Datelike, Duration, Local, NaiveDate, Timelike};
use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::{cell::RefCell, collections::BTreeMap, path::PathBuf, rc::Rc, sync::atomic::Ordering::Relaxed};
use tray_icon::{menu::{Menu, MenuEvent, MenuItem}, Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
slint::include_modules!();

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Day { left: u64, right: u64, wheel: u64, keys: u64, on: u64, apps: BTreeMap<String, u64> }
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Store { days: BTreeMap<NaiveDate, Day>, awake: u64, jalali: bool }

impl Store {
    fn load(path: &PathBuf) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else { return Self::default() };
        serde_json::from_str(&text).unwrap_or_else(|_| {
            let _ = std::fs::rename(path, path.with_extension("bak")); // never overwrite unreadable history
            Self::default()
        })
    }
    fn save(&self, path: &PathBuf) {
        let tmp = path.with_extension("tmp");
        if serde_json::to_vec(self).ok().and_then(|v| std::fs::write(&tmp, v).ok()).is_some() {
            let _ = std::fs::rename(tmp, path);
        }
    }
    fn tick(&mut self) {
        let now = Local::now();
        let awake = win::awake_secs();
        // a smaller counter than last time means the PC rebooted
        let delta = if awake >= self.awake { awake - self.awake } else { awake };
        self.awake = awake;
        let delta = delta.min(now.num_seconds_from_midnight() as u64);
        let day = self.days.entry(now.date_naive()).or_default();
        day.on += delta;
        day.left += win::LEFT.swap(0, Relaxed);
        day.right += win::RIGHT.swap(0, Relaxed);
        day.wheel += win::WHEEL.swap(0, Relaxed);
        day.keys += win::KEYS.swap(0, Relaxed);
        // a large gap means KeyPulse was not watching, so no app gets it
        if delta <= 5 {
            if let Some(app) = win::foreground_app() { *day.apps.entry(app).or_default() += delta; }
        }
    }
}
fn time(s: u64) -> String { format!("{}h {:02}m", s / 3600, s % 3600 / 60) }
fn rows(v: Vec<(String, String)>) -> ModelRc<Row> {
    let v: Vec<Row> = v.into_iter().map(|(n, x)| Row { name: n.into(), value: x.into() }).collect();
    ModelRc::new(VecModel::from(v))
}
fn show(ui: &App, store: &Store) {
    let j = ui.get_calendar() == 1;
    let today = Local::now().date_naive();
    let back = |n| today - Duration::days(n);
    let range = match ui.get_period() {
        0 => Some((today, today)),
        1 => { // previous Saturday..Friday
            let start = back(((today.weekday().num_days_from_sunday() + 1) % 7) as i64 + 7);
            Some((start, start + Duration::days(6)))
        }
        2 => Some(cal::last_month(today, j)),
        3 => Some((back(89), today)),
        4 => Some((back(364), today)),
        _ => {
            let from = cal::parse(&ui.get_from(), j);
            let to: SharedString = ui.get_to();
            let to = if to.trim().is_empty() { from } else { cal::parse(&to, j) };
            from.zip(to).filter(|(a, b)| a <= b)
        }
    };
    let mut total = Day::default();
    let mut list = Vec::new();
    if let Some((a, b)) = range {
        for (date, d) in store.days.range(a..=b).rev() {
            total.left += d.left; total.right += d.right; total.wheel += d.wheel; total.keys += d.keys; total.on += d.on;
            for (n, s) in &d.apps { *total.apps.entry(n.clone()).or_default() += s; }
            list.push((cal::format(*date, j), format!("{} · {} · {}", time(d.on), d.left + d.right, d.keys)));
        }
        ui.set_range(format!("{}  to  {}", cal::format(a, j), cal::format(b, j)).into());
    } else {
        ui.set_range("Enter a valid date (YYYY-MM-DD) in the selected calendar.".into());
    }
    ui.set_left(total.left.to_string().into());
    ui.set_right(total.right.to_string().into());
    ui.set_scroll((total.wheel / 120).to_string().into());
    ui.set_keys(total.keys.to_string().into());
    ui.set_on_time(time(total.on).into());
    let mut apps: Vec<_> = total.apps.into_iter().collect();
    apps.sort_by(|a, b| b.1.cmp(&a.1));
    ui.set_apps(rows(apps.into_iter().map(|(n, s)| (n, time(s))).collect()));
    ui.set_days(rows(list));
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if win::already_running() { return Ok(()); }
    let dir = PathBuf::from(std::env::var("APPDATA")?).join("KeyPulse");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("data.json");
    let store = Rc::new(RefCell::new(Store::load(&path)));
    let ui = App::new()?;
    ui.set_calendar(store.borrow().jalali as i32);
    win::start_hooks();
    ui.set_version(update::VERSION.into());
    let (tx, rx) = std::sync::mpsc::channel();
    update::watch(tx.clone());
    let pending: Rc<RefCell<Option<update::Release>>> = Rc::default();
    let (weak, next, sender) = (ui.as_weak(), pending.clone(), tx);
    ui.on_install(move || {
        let (Some(ui), Some(r)) = (weak.upgrade(), next.borrow().clone()) else { return };
        ui.set_updating(true);
        ui.set_update_text(format!("Downloading version {}...", r.version).into());
        update::download(r, sender.clone());
    });

    let (weak, s) = (ui.as_weak(), store.clone());
    ui.on_refresh(move || if let Some(ui) = weak.upgrade() {
        s.borrow_mut().jalali = ui.get_calendar() == 1;
        show(&ui, &s.borrow());
    });

    let open = MenuItem::new("Open KeyPulse", true, None);
    let quit = MenuItem::new("Exit", true, None);
    let menu = Menu::new();
    menu.append_items(&[&open, &quit])?;
    let rgba: Vec<u8> = (0..32 * 32).flat_map(|i| {
        let (x, y) = (i % 32, i / 32);
        let bar = (x / 6 == 1 && y > 16) || (x / 6 == 2 && y > 6) || (x / 6 == 3 && y > 12);
        if bar && x % 6 < 4 && y < 27 { [255, 255, 255, 255] } else { [0, 103, 192, 255] }
    }).collect();
    let _tray = TrayIconBuilder::new().with_menu(Box::new(menu)).with_menu_on_left_click(false)
        .with_tooltip("KeyPulse").with_icon(Icon::from_rgba(rgba, 32, 32)?).build()?;

    let timer = Timer::default();
    let (weak, s, p, mut n) = (ui.as_weak(), store.clone(), path.clone(), 0u32);
    timer.start(TimerMode::Repeated, std::time::Duration::from_millis(250), move || {
        let Some(ui) = weak.upgrade() else { return };
        let mut wanted = false;
        while let Ok(e) = TrayIconEvent::receiver().try_recv() {
            wanted |= matches!(e, TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. });
        }
        while let Ok(e) = MenuEvent::receiver().try_recv() {
            if e.id == *open.id() { wanted = true; }
            if e.id == *quit.id() { let _ = slint::quit_event_loop(); }
        }
        wanted |= update::OPEN.swap(false, Relaxed);
        while let Ok(msg) = rx.try_recv() {
            match msg {
                update::Msg::Found(r) => if !ui.get_updating() {
                    if pending.borrow().as_ref().map(|p| &p.version) != Some(&r.version) { update::notify(&r.version); }
                    ui.set_update_text(format!("Version {} is available.", r.version).into());
                    *pending.borrow_mut() = Some(r);
                },
                update::Msg::Ready(setup) => {
                    s.borrow().save(&p);
                    win::release_mutex(); // otherwise the silent installer aborts
                    match std::process::Command::new(setup).args(["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]).spawn() {
                        Ok(_) => { let _ = slint::quit_event_loop(); }
                        Err(e) => { ui.set_updating(false); ui.set_update_text(format!("Update failed: {e}").into()); }
                    }
                }
                update::Msg::Failed(e) => { ui.set_updating(false); ui.set_update_text(format!("Update failed: {e}").into()); }
            }
        }
        if wanted { let _ = ui.show(); ui.window().set_minimized(false); }
        n += 1;
        if n % 4 == 0 {
            s.borrow_mut().tick();
            if ui.window().is_visible() { show(&ui, &s.borrow()); }
        }
        if n % 40 == 0 { s.borrow().save(&p); }
    });

    store.borrow_mut().tick();
    show(&ui, &store.borrow());
    if !std::env::args().any(|a| a == "--background") { ui.show()?; }
    slint::run_event_loop_until_quit()?;
    store.borrow_mut().tick();
    store.borrow().save(&path);
    Ok(())
}
