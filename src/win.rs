use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use windows_sys::Win32::{Foundation::*, System::{StationsAndDesktops::*, Threading::*}, UI::{Input::*, WindowsAndMessaging::*}};
pub static LEFT: AtomicU64 = AtomicU64::new(0);
pub static RIGHT: AtomicU64 = AtomicU64::new(0);
pub static WHEEL: AtomicU64 = AtomicU64::new(0);
pub static KEYS: AtomicU64 = AtomicU64::new(0);
static DOWN: [AtomicBool; 256] = [const { AtomicBool::new(false) }; 256];
#[link(name = "kernel32")]
extern "system" { fn QueryUnbiasedInterruptTime(t: *mut u64) -> i32; }
/// Seconds the PC has been awake (sleep and hibernation excluded).
pub fn awake_secs() -> u64 { let mut t = 0; unsafe { QueryUnbiasedInterruptTime(&mut t) }; t / 10_000_000 }

unsafe extern "system" fn keyboard(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 {
        let vk = ((*(l as *const KBDLLHOOKSTRUCT)).vkCode & 255) as usize;
        match w as u32 {
            // held keys auto-repeat: count only the first press
            WM_KEYDOWN | WM_SYSKEYDOWN => if !DOWN[vk].swap(true, Relaxed) { KEYS.fetch_add(1, Relaxed); },
            WM_KEYUP | WM_SYSKEYUP => DOWN[vk].store(false, Relaxed),
            _ => {}
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, w, l)
}
unsafe extern "system" fn mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 {
        match w as u32 {
            WM_LBUTTONDOWN => { LEFT.fetch_add(1, Relaxed); }
            WM_RBUTTONDOWN => { RIGHT.fetch_add(1, Relaxed); }
            // raw delta; 120 = one notch (touchpads send fractions)
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                let d = ((*(l as *const MSLLHOOKSTRUCT)).mouseData >> 16) as u16 as i16;
                WHEEL.fetch_add(d.unsigned_abs() as u64, Relaxed);
            }
            _ => {}
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, w, l)
}
/// winit subscribes to raw keyboard input, and Windows then skips our low-level
/// keyboard hook while a KeyPulse window is focused. Unsubscribe.
pub fn drop_raw_input() {
    let device = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: RIDEV_REMOVE, hwndTarget: std::ptr::null_mut() };
    unsafe { RegisterRawInputDevices(&device, 1, std::mem::size_of::<RAWINPUTDEVICE>() as u32) };
}
pub fn start_hooks() {
    std::thread::spawn(|| unsafe {
        SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), std::ptr::null_mut(), 0);
        SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), std::ptr::null_mut(), 0);
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {}
    });
}
/// Name of the foreground app, or None when the screen is locked.
pub fn foreground_app() -> Option<String> {
    unsafe {
        let desk = OpenInputDesktop(0, 0, 0x100);
        if desk.is_null() { return None; }
        CloseDesktop(desk);
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() { return None; }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(p, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(p);
        if ok == 0 { return None; }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        let stem = std::path::Path::new(&path).file_stem()?.to_string_lossy().into_owned();
        Some(match stem.to_lowercase().as_str() {
            "lockapp" | "logonui" => return None,
            "code" => "VS Code".into(), "chrome" => "Google Chrome".into(), "msedge" => "Microsoft Edge".into(),
            "firefox" => "Firefox".into(), "explorer" => "File Explorer".into(), _ => stem,
        })
    }
}
static MUTEX: AtomicU64 = AtomicU64::new(0);
pub fn release_mutex() { unsafe { CloseHandle(MUTEX.swap(0, Relaxed) as usize as HANDLE); } }
pub fn already_running() -> bool {
    let name: Vec<u16> = "KeyPulseMutex\0".encode_utf16().collect();
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        MUTEX.store(handle as usize as u64, Relaxed);
        GetLastError() == ERROR_ALREADY_EXISTS
    }
}
