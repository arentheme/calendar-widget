use std::ffi::c_void;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{GetLastError, LocalFree, ERROR_ALREADY_EXISTS, HWND, RECT};
use windows_sys::Win32::Globalization::{GetLocaleInfoEx, GetUserDefaultLocaleName};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CLOAK, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows_sys::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB,
};
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY, HKEY_CURRENT_USER, REG_SZ,
    RRF_RT_REG_BINARY, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
};
use windows_sys::Win32::System::Threading::{
    AttachThreadInput, CreateMutexW, GetCurrentThreadId, GetThreadTimes, OpenThread, THREAD_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows_sys::Win32::UI::Shell::{SetCurrentProcessExplicitAppUserModelID, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, FindWindowW, GetForegroundWindow, GetWindowLongPtrW, GetWindowThreadProcessId, IsWindowVisible,
    PostMessageW, GWL_EXSTYLE, WM_PAINT, WS_EX_TOPMOST,
    SetForegroundWindow, ShowWindow, SystemParametersInfoW, SW_HIDE, SW_SHOW, SW_SHOWNORMAL, WM_CLOSE,
};

pub const WINDOW_TITLE: &str = "Calendar Widget";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "CalendarWidget";
const SPI_GETWORKAREA: u32 = 0x0030;
const LOCALE_IFIRSTDAYOFWEEK: u32 = 0x100C;
const LOCALE_STIMEFORMAT: u32 = 0x1003;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

pub fn acquire_single_instance() -> bool {
    unsafe {
        let profile = std::env::var("CALENDAR_WIDGET_PROFILE").unwrap_or_default();
        let name = wide(&format!("Local\\CalendarWidget.SingleInstance{profile}"));
        let handle = CreateMutexW(null(), 0, name.as_ptr());
        if !handle.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            let title = wide(WINDOW_TITLE);
            let hwnd = FindWindowW(null(), title.as_ptr());
            if !hwnd.is_null() {
                ShowWindow(hwnd, SW_SHOW);
                SetForegroundWindow(hwnd);
            }
            return false;
        }
        true
    }
}

pub fn find_own_window() -> isize {
    let title = wide(WINDOW_TITLE);
    unsafe { FindWindowW(null(), title.as_ptr()) as isize }
}

pub fn show_window(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        let hwnd = hwnd as HWND;
        ShowWindow(hwnd, SW_SHOW);
        if SetForegroundWindow(hwnd) == 0 {
            let fg = GetForegroundWindow();
            let fg_thread = GetWindowThreadProcessId(fg, null_mut());
            let me = GetCurrentThreadId();
            if fg_thread != 0 && fg_thread != me {
                AttachThreadInput(me, fg_thread, 1);
                BringWindowToTop(hwnd);
                SetForegroundWindow(hwnd);
                AttachThreadInput(me, fg_thread, 0);
            }
        }
    }
}

pub fn default_window_rect(w: f32, h: f32) -> (f32, f32, f32, f32) {
    let (_, wt, wr, wb) = work_area_points();
    let h = h.min(wb - wt - 24.0);
    (wr - w - 12.0, wb - h - 12.0, w, h)
}

pub fn set_app_id(id: &str) {
    let w = wide(id);
    unsafe {
        SetCurrentProcessExplicitAppUserModelID(w.as_ptr());
    }
}

pub fn reg_set_string(path: &str, name: &str, value: &str) {
    let (p, n, v) = (wide(path), wide(name), wide(value));
    unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, p.as_ptr(), n.as_ptr(), REG_SZ, v.as_ptr() as *const c_void, (v.len() * 2) as u32);
    }
}

pub fn modifier_state() -> (bool, bool, bool) {
    let down = |vk: u16| unsafe { GetAsyncKeyState(vk as i32) as u16 & 0x8000 != 0 };
    (down(VK_CONTROL), down(VK_MENU), down(VK_SHIFT))
}

pub fn hide_window(hwnd: isize) {
    if hwnd != 0 {
        unsafe { ShowWindow(hwnd as HWND, SW_HIDE) };
    }
}

pub fn is_window_visible(hwnd: isize) -> bool {
    hwnd != 0 && unsafe { IsWindowVisible(hwnd as HWND) } != 0
}

pub fn toggle_window(hwnd: isize) {
    if is_window_visible(hwnd) && is_in_front(hwnd) {
        hide_window(hwnd);
    } else {
        show_window(hwnd);
    }
}

pub fn toggle_window_at(hwnd: isize, x: i32, y: i32) {
    if is_window_visible(hwnd) && is_in_front(hwnd) {
        hide_window(hwnd);
    } else {
        move_to_monitor_at(hwnd, x, y);
        show_window(hwnd);
    }
}

fn move_to_monitor_at(hwnd: isize, x: i32, y: i32) {
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER};
    if hwnd == 0 {
        return;
    }
    unsafe {
        let h = hwnd as HWND;
        let pt = windows_sys::Win32::Foundation::POINT { x, y };
        let target = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        if target.is_null() || MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) == target {
            return;
        }
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(target, &mut mi) == 0 {
            return;
        }
        let work = mi.rcWork;
        let (mut dx, mut dy) = (96u32, 96u32);
        GetDpiForMonitor(target, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let margin = (12 * dx / 96) as i32;
        let place = || {
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetWindowRect(h, &mut r);
            let (w, hgt) = (r.right - r.left, r.bottom - r.top);
            let right = x >= (work.left + work.right) / 2;
            let bottom = y >= (work.top + work.bottom) / 2;
            let nx = if right { work.right - w - margin } else { work.left + margin };
            let ny = if bottom { work.bottom - hgt - margin } else { work.top + margin };
            SetWindowPos(h, null_mut(), nx.max(work.left), ny.max(work.top), 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        };
        place();
        place();
    }
}

fn is_in_front(hwnd: isize) -> bool {
    unsafe {
        let h = hwnd as HWND;
        GetForegroundWindow() == h || (GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST) != 0
    }
}

pub fn post_close(hwnd: isize) {
    if hwnd != 0 {
        unsafe { PostMessageW(hwnd as HWND, WM_CLOSE, 0, 0) };
    }
}

pub fn spawn_paint_watchdog(hwnd: isize) {
    let ui_thread = unsafe { GetCurrentThreadId() };
    let spawned = std::thread::Builder::new().name("paint-watchdog".into()).spawn(move || unsafe {
        let handle = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, ui_thread);
        if handle.is_null() {
            return;
        }
        let cpu_ms = || {
            let zero = || windows_sys::Win32::Foundation::FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
            let (mut c, mut e, mut k, mut u) = (zero(), zero(), zero(), zero());
            GetThreadTimes(handle, &mut c, &mut e, &mut k, &mut u);
            let ticks = |t: &windows_sys::Win32::Foundation::FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
            (ticks(&k) + ticks(&u)) / 10_000
        };
        let mut last = cpu_ms();
        let mut last_logged: Option<std::time::Instant> = None;
        loop {
            let hidden = !is_window_visible(hwnd);
            std::thread::sleep(std::time::Duration::from_millis(if hidden { 100 } else { 1000 }));
            let now = cpu_ms();
            if hidden && !is_window_visible(hwnd) && now.saturating_sub(last) > 50 {
                PostMessageW(hwnd as HWND, WM_PAINT, 0, 0);
                if last_logged.is_none_or(|t| t.elapsed().as_secs() >= 3600) {
                    last_logged = Some(std::time::Instant::now());
                    crate::applog::info!("paint watchdog: released a repaint loop while hidden (logged at most hourly)");
                }
            }
            last = now;
        }
    });
    let _ = spawned;
}

pub fn set_cloaked(hwnd: isize, cloaked: bool) {
    if hwnd == 0 {
        return;
    }
    let value: i32 = cloaked as i32;
    unsafe {
        DwmSetWindowAttribute(hwnd as HWND, DWMWA_CLOAK as u32, &value as *const _ as *const c_void, 4);
    }
}

pub fn style_window(hwnd: isize, border_rgb: [u8; 3]) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        let pref = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            hwnd as HWND,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &pref as *const _ as *const c_void,
            std::mem::size_of_val(&pref) as u32,
        );
        let colorref: u32 =
            border_rgb[0] as u32 | (border_rgb[1] as u32) << 8 | (border_rgb[2] as u32) << 16;
        DwmSetWindowAttribute(
            hwnd as HWND,
            DWMWA_BORDER_COLOR as u32,
            &colorref as *const _ as *const c_void,
            4,
        );
    }
}

pub fn work_area_points() -> (f32, f32, f32, f32) {
    unsafe {
        let mut r = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut _ as *mut c_void, 0);
        let scale = (GetDpiForSystem().max(96) as f32) / 96.0;
        (
            r.left as f32 / scale,
            r.top as f32 / scale,
            r.right as f32 / scale,
            r.bottom as f32 / scale,
        )
    }
}

pub fn open_url(url: &str) {
    let op = wide("open");
    let file = wide(url);
    unsafe {
        ShellExecuteW(null_mut(), op.as_ptr(), file.as_ptr(), null(), null(), SW_SHOWNORMAL);
    }
}

pub fn dpapi_protect(data: &[u8]) -> Option<Vec<u8>> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
        if CryptProtectData(&input, null(), null(), null(), null(), 0, &mut out) == 0 {
            return None;
        }
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData as _);
        Some(v)
    }
}

pub fn dpapi_unprotect(data: &[u8]) -> Option<Vec<u8>> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
        if CryptUnprotectData(&input, null_mut(), null(), null(), null(), 0, &mut out) == 0 {
            return None;
        }
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData as _);
        Some(v)
    }
}

fn reg_dword(root: HKEY, path: &str, name: &str) -> Option<u32> {
    let (p, n) = (wide(path), wide(name));
    let mut data: u32 = 0;
    let mut size: u32 = 4;
    let rc = unsafe {
        RegGetValueW(root, p.as_ptr(), n.as_ptr(), RRF_RT_REG_DWORD, null_mut(), &mut data as *mut _ as *mut c_void, &mut size)
    };
    (rc == 0).then_some(data)
}

fn reg_binary(root: HKEY, path: &str, name: &str) -> Option<Vec<u8>> {
    let (p, n) = (wide(path), wide(name));
    let mut buf = vec![0u8; 256];
    let mut size = buf.len() as u32;
    let rc = unsafe {
        RegGetValueW(root, p.as_ptr(), n.as_ptr(), RRF_RT_REG_BINARY, null_mut(), buf.as_mut_ptr() as *mut c_void, &mut size)
    };
    (rc == 0).then(|| {
        buf.truncate(size as usize);
        buf
    })
}

fn reg_string(root: HKEY, path: &str, name: &str) -> Option<String> {
    let (p, n) = (wide(path), wide(name));
    let mut buf = vec![0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    let rc = unsafe {
        RegGetValueW(root, p.as_ptr(), n.as_ptr(), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr() as *mut c_void, &mut size)
    };
    (rc == 0).then(|| from_wide(&buf))
}

pub fn system_prefers_light() -> bool {
    reg_dword(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        "AppsUseLightTheme",
    )
    .map(|v| v != 0)
    .unwrap_or(false)
}

pub fn accent_color(dark: bool) -> Option<[u8; 3]> {
    let palette = reg_binary(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent",
        "AccentPalette",
    )?;
    if palette.len() < 32 {
        return None;
    }
    let i = if dark { 1 } else { 4 } * 4;
    Some([palette[i], palette[i + 1], palette[i + 2]])
}

pub fn autostart_enabled() -> bool {
    reg_string(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE).is_some()
}

pub fn set_autostart(enable: bool, hidden: bool) {
    if enable {
        let Ok(exe) = std::env::current_exe() else { return };
        let flag = if hidden { " --hidden" } else { "" };
        reg_set_string(RUN_KEY, RUN_VALUE, &format!("\"{}\"{flag}", exe.display()));
    } else {
        let (key, name) = (wide(RUN_KEY), wide(RUN_VALUE));
        unsafe {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
        }
    }
}

pub fn user_locale() -> String {
    let mut buf = [0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    if n > 0 {
        from_wide(&buf)
    } else {
        "en-US".into()
    }
}

fn locale_info(kind: u32) -> Option<String> {
    let mut buf = [0u16; 128];
    let n = unsafe { GetLocaleInfoEx(null(), kind, buf.as_mut_ptr(), buf.len() as i32) };
    (n > 0).then(|| from_wide(&buf))
}

pub fn first_day_of_week() -> chrono::Weekday {
    let n: u8 = locale_info(LOCALE_IFIRSTDAYOFWEEK).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    match n {
        5 => chrono::Weekday::Sat,
        6 => chrono::Weekday::Sun,
        _ => chrono::Weekday::Mon,
    }
}

pub fn uses_24h() -> bool {
    locale_info(LOCALE_STIMEFORMAT).map(|f| f.contains('H')).unwrap_or(true)
}

pub fn windows_time_zone() -> Option<String> {
    use windows_sys::Win32::System::Time::{GetDynamicTimeZoneInformation, DYNAMIC_TIME_ZONE_INFORMATION};
    let mut info: DYNAMIC_TIME_ZONE_INFORMATION = unsafe { std::mem::zeroed() };
    let r = unsafe { GetDynamicTimeZoneInformation(&mut info) };
    let name = from_wide(&info.TimeZoneKeyName);
    (r != u32::MAX && !name.is_empty()).then_some(name)
}

pub fn iana_time_zone() -> Option<String> {
    iana_time_zone::get_timezone().ok().filter(|z| !z.is_empty())
}

pub fn user_region() -> Option<String> {
    let loc = user_locale();
    let region = loc.rsplit('-').next()?;
    (region.len() == 2 && region.chars().all(|c| c.is_ascii_alphabetic())).then(|| region.to_ascii_uppercase())
}

pub fn country_name(locale: &str) -> Option<String> {
    const LOCALE_SLOCALIZEDCOUNTRYNAME: u32 = 0x0006;
    let name = wide(locale);
    let mut buf = [0u16; 128];
    let n = unsafe { GetLocaleInfoEx(name.as_ptr(), LOCALE_SLOCALIZEDCOUNTRYNAME, buf.as_mut_ptr(), buf.len() as i32) };
    (n > 1).then(|| from_wide(&buf))
}

pub fn json_file_dialog(owner: isize, save: bool, default_name: &str) -> Option<std::path::PathBuf> {
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT,
        OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };
    let filter: Vec<u16> = "JSON (*.json)\0*.json\0\0".encode_utf16().collect();
    let ext = wide("json");
    let mut file = [0u16; 1024];
    if save {
        for (dst, src) in file.iter_mut().zip(default_name.encode_utf16().take(1000)) {
            *dst = src;
        }
    }
    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = owner as HWND;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.nFilterIndex = 1;
    ofn.lpstrFile = file.as_mut_ptr();
    ofn.nMaxFile = file.len() as u32;
    ofn.lpstrDefExt = ext.as_ptr();
    ofn.Flags = OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST
        | if save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST };
    let ok = unsafe { if save { GetSaveFileNameW(&mut ofn) } else { GetOpenFileNameW(&mut ofn) } };
    (ok != 0).then(|| std::path::PathBuf::from(from_wide(&file)))
}

pub fn fonts_dir() -> std::path::PathBuf {
    let windir = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
    std::path::PathBuf::from(windir).join("Fonts")
}
