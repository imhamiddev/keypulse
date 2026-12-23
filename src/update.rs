use sha2::{Digest, Sha256};
use std::{error::Error, path::PathBuf, sync::{atomic::{AtomicBool, Ordering::Relaxed}, mpsc::Sender}, thread, time::Duration};
use tauri_winrt_notification::Toast;

pub const VERSION: &str = match option_env!("KEYPULSE_VERSION") { Some(v) => v, None => "0.0.0" };
const API: &str = "https://api.github.com/repos/imhamiddev/keypulse/releases/latest";
/// Set when the user clicks the notification.
pub static OPEN: AtomicBool = AtomicBool::new(false);

#[derive(Clone)]
pub struct Release { pub version: String, url: String, sha256: String }
pub enum Msg { Found(Release), Ready(PathBuf), Failed(String) }

fn numbers(v: &str) -> Vec<u32> { v.split('.').filter_map(|x| x.parse().ok()).collect() }
fn get(url: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut r = ureq::get(url).header("User-Agent", "KeyPulse").call()?;
    Ok(r.body_mut().with_config().limit(200 << 20).read_to_vec()?)
}
fn latest() -> Result<Option<Release>, Box<dyn Error>> {
    let j: serde_json::Value = serde_json::from_slice(&get(API)?)?;
    let version = j["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    if numbers(&version) <= numbers(VERSION) { return Ok(None); }
    let asset = j["assets"].as_array().and_then(|a| a.iter().find(|a| a["name"] == "KeyPulse-Setup.exe"));
    Ok(asset.and_then(|a| Some(Release {
        version,
        url: a["browser_download_url"].as_str()?.into(),
        sha256: a["digest"].as_str()?.strip_prefix("sha256:")?.into(),
    })))
}
/// Checks at startup and every 6 hours; retries in 5 minutes while offline.
pub fn watch(tx: Sender<Msg>) {
    thread::spawn(move || loop {
        let wait = match latest() {
            Ok(found) => {
                if let Some(r) = found { if tx.send(Msg::Found(r)).is_err() { return; } }
                6 * 3600
            }
            Err(_) => 300,
        };
        thread::sleep(Duration::from_secs(wait));
    });
}
fn fetch(r: &Release) -> Result<PathBuf, Box<dyn Error>> {
    let bytes = get(&r.url)?;
    let hash: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if hash != r.sha256 { return Err("checksum mismatch".into()); }
    let path = std::env::temp_dir().join(format!("KeyPulse-Setup-{}.exe", r.version));
    std::fs::write(&path, bytes)?;
    Ok(path)
}
pub fn download(r: Release, tx: Sender<Msg>) {
    thread::spawn(move || {
        let _ = tx.send(match fetch(&r) { Ok(p) => Msg::Ready(p), Err(e) => Msg::Failed(e.to_string()) });
    });
}
pub fn notify(version: &str) {
    let _ = Toast::new("KeyPulse")
        .title("KeyPulse update available")
        .text1(&format!("Version {version} is ready to install."))
        .on_activated(|_| { OPEN.store(true, Relaxed); Ok(()) })
        .show();
}
