use crate::config::Hotkey;
use crate::platform;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU8, Ordering};
use std::sync::Mutex;

use windows_sys::Win32::Foundation::{LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, FindWindowExW, FindWindowW, GetAncestor, GetClassNameW, GetMessageW, GetWindowRect, PeekMessageW,
    PostThreadMessageW, WindowFromPoint, GA_ROOT,
    SetWindowsHookExW, UnhookWindowsHookEx, HHOOK, MSG, MSLLHOOKSTRUCT, PM_NOREMOVE, WH_MOUSE_LL, WM_APP,
    WM_HOTKEY, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_USER,
};

const WM_RECONFIGURE: u32 = WM_APP + 1;
const WM_TOGGLE: u32 = WM_APP + 2;
const HOTKEY_ID: i32 = 1;

static THREAD_ID: AtomicU32 = AtomicU32::new(0);
static TARGET: AtomicIsize = AtomicIsize::new(0);
static CLOCK_ENABLED: AtomicBool = AtomicBool::new(false);
static SWALLOW_UP: AtomicBool = AtomicBool::new(false);
static HOTKEY: Mutex<Option<Hotkey>> = Mutex::new(None);
static CLOCK_RECTS: Mutex<Vec<RECT>> = Mutex::new(Vec::new());
static HOTKEY_STATE: AtomicU8 = AtomicU8::new(0);

pub fn start(hwnd: isize, hotkey: Option<Hotkey>, clock: bool, notify: impl Fn() + Send + 'static) {
    TARGET.store(hwnd, Ordering::SeqCst);
    store(hotkey, clock);
    std::thread::Builder::new()
        .name("shell-input".into())
        .spawn(move || unsafe { run(notify) })
        .ok();
    std::thread::Builder::new().name("clock-locator".into()).spawn(locate_clocks).ok();
}

fn locate_clocks() {
    let mut uia = None;
    let mut last_count = usize::MAX;
    loop {
        if CLOCK_ENABLED.load(Ordering::Relaxed) {
            let rects = unsafe { find_clocks(&mut uia) };
            if rects.len() != last_count {
                last_count = rects.len();
                match last_count {
                    0 => crate::applog::warning!("taskbar clock: not found, clicks on it are not intercepted"),
                    n => crate::applog::info!("taskbar clock: found on {n} taskbar(s)"),
                }
            }
            if let Ok(mut r) = CLOCK_RECTS.lock() {
                *r = rects;
            }
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
}

unsafe fn taskbars() -> Vec<windows_sys::Win32::Foundation::HWND> {
    let mut out = Vec::new();
    let tray = FindWindowW(wide("Shell_TrayWnd").as_ptr(), null());
    if !tray.is_null() {
        out.push(tray);
    }
    let class = wide("Shell_SecondaryTrayWnd");
    let mut sec = FindWindowExW(null_mut(), null_mut(), class.as_ptr(), null());
    while !sec.is_null() {
        out.push(sec);
        sec = FindWindowExW(null_mut(), sec, class.as_ptr(), null());
    }
    out
}

unsafe fn find_clocks(uia: &mut Option<windows::Win32::UI::Accessibility::IUIAutomation>) -> Vec<RECT> {
    let mut rects = Vec::new();
    for bar in taskbars() {
        let notify = FindWindowExW(bar, null_mut(), wide("TrayNotifyWnd").as_ptr(), null());
        let classic = [
            FindWindowExW(notify, null_mut(), wide("TrayClockWClass").as_ptr(), null()),
            FindWindowExW(bar, null_mut(), wide("ClockButton").as_ptr(), null()),
        ];
        let mut found = false;
        for hwnd in classic.into_iter().filter(|h| !h.is_null()) {
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            if GetWindowRect(hwnd, &mut r) != 0 && r.right > r.left {
                rects.push(r);
                found = true;
            }
        }
        if !found {
            rects.extend(xaml_clocks(uia, bar));
        }
    }
    rects
}

unsafe fn xaml_clocks(
    uia: &mut Option<windows::Win32::UI::Accessibility::IUIAutomation>,
    bar: windows_sys::Win32::Foundation::HWND,
) -> Vec<RECT> {
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_ClassNamePropertyId};

    if uia.is_none() {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        *uia = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok();
    }
    let Some(automation) = uia.as_ref() else { return Vec::new() };
    let lookup = || -> windows::core::Result<Vec<RECT>> {
        let root = automation.ElementFromHandle(windows::Win32::Foundation::HWND(bar as _))?;
        let cond = automation.CreatePropertyCondition(UIA_ClassNamePropertyId, &VARIANT::from("SystemTray.OmniButton"))?;
        let found = root.FindAll(TreeScope_Descendants, &cond)?;
        let mut out = Vec::new();
        for i in 0..found.Length()? {
            let r = found.GetElement(i)?.CurrentBoundingRectangle()?;
            if r.right > r.left {
                out.push(RECT { left: r.left, top: r.top, right: r.right, bottom: r.bottom });
            }
        }
        Ok(out)
    };
    lookup().unwrap_or_default()
}

pub fn configure(hotkey: Option<Hotkey>, clock: bool) {
    store(hotkey, clock);
    let tid = THREAD_ID.load(Ordering::SeqCst);
    if tid != 0 {
        unsafe { PostThreadMessageW(tid, WM_RECONFIGURE, 0, 0) };
    }
}

pub fn hotkey_failed() -> bool {
    HOTKEY_STATE.load(Ordering::SeqCst) == 2
}

fn store(hotkey: Option<Hotkey>, clock: bool) {
    if let Ok(mut h) = HOTKEY.lock() {
        *h = hotkey;
    }
    CLOCK_ENABLED.store(clock, Ordering::SeqCst);
}

unsafe fn run(notify: impl Fn()) {
    THREAD_ID.store(GetCurrentThreadId(), Ordering::SeqCst);
    let mut msg: MSG = std::mem::zeroed();
    PeekMessageW(&mut msg, null_mut(), WM_USER, WM_USER, PM_NOREMOVE);

    let mut hook: HHOOK = null_mut();
    apply(&mut hook);
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        match msg.message {
            WM_HOTKEY => {
                platform::toggle_window(TARGET.load(Ordering::SeqCst));
                notify();
            }
            WM_TOGGLE => {
                platform::toggle_window_at(TARGET.load(Ordering::SeqCst), msg.wParam as i32, msg.lParam as i32);
                notify();
            }
            WM_RECONFIGURE => apply(&mut hook),
            _ => {}
        }
    }
}

unsafe fn apply(hook: &mut HHOOK) {
    UnregisterHotKey(null_mut(), HOTKEY_ID);
    let hotkey = HOTKEY.lock().ok().and_then(|h| *h);
    let state = match hotkey {
        Some(h) => {
            let mut mods = MOD_NOREPEAT;
            if h.ctrl {
                mods |= MOD_CONTROL;
            }
            if h.alt {
                mods |= MOD_ALT;
            }
            if h.shift {
                mods |= MOD_SHIFT;
            }
            if h.win {
                mods |= MOD_WIN;
            }
            if RegisterHotKey(null_mut(), HOTKEY_ID, mods, h.vk) != 0 {
                1
            } else {
                crate::applog::warning!("hotkey: could not register (vk {:#x}); another app probably uses it", h.vk);
                2
            }
        }
        None => 0,
    };
    HOTKEY_STATE.store(state, Ordering::SeqCst);

    let want_hook = CLOCK_ENABLED.load(Ordering::SeqCst);
    if want_hook && hook.is_null() {
        *hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), GetModuleHandleW(null()), 0);
    } else if !want_hook && !hook.is_null() {
        UnhookWindowsHookEx(*hook);
        *hook = null_mut();
    }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && CLOCK_ENABLED.load(Ordering::Relaxed) {
        let info = &*(lparam as *const MSLLHOOKSTRUCT);
        match wparam as u32 {
            WM_LBUTTONDOWN if over_taskbar_clock(info.pt) => {
                SWALLOW_UP.store(true, Ordering::SeqCst);
                PostThreadMessageW(THREAD_ID.load(Ordering::SeqCst), WM_TOGGLE, info.pt.x as usize, info.pt.y as isize);
                return 1;
            }
            WM_LBUTTONUP if SWALLOW_UP.swap(false, Ordering::SeqCst) => return 1,
            _ => {}
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn over_taskbar_clock(pt: POINT) -> bool {
    let hit = WindowFromPoint(pt);
    if hit.is_null() {
        return false;
    }
    let mut buf = [0u16; 32];
    let n = GetClassNameW(GetAncestor(hit, GA_ROOT), buf.as_mut_ptr(), buf.len() as i32);
    let class = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    if class != "Shell_TrayWnd" && class != "Shell_SecondaryTrayWnd" {
        return false;
    }
    let Ok(rects) = CLOCK_RECTS.try_lock() else { return false };
    rects.iter().any(|r| pt.x >= r.left && pt.x < r.right && pt.y >= r.top && pt.y < r.bottom)
}

pub fn taskbar_clock_supported() -> bool {
    unsafe { !FindWindowW(wide("Shell_TrayWnd").as_ptr(), null()).is_null() }
}
