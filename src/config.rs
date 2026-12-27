use crate::i18n::Lang;
use crate::model::Event;
use crate::platform;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProviderKind {
    Google,
    Microsoft,
    ICloud,
    CalDav,
    Ics,
}

impl ProviderKind {
    pub const ALL: [ProviderKind; 5] = [
        ProviderKind::Google,
        ProviderKind::Microsoft,
        ProviderKind::ICloud,
        ProviderKind::CalDav,
        ProviderKind::Ics,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ProviderKind::Google => "Google Calendar",
            ProviderKind::Microsoft => "Outlook / Microsoft 365",
            ProviderKind::ICloud => "iCloud",
            ProviderKind::CalDav => "CalDAV",
            ProviderKind::Ics => "ICS",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CalendarInfo {
    pub id: String,
    pub name: String,
    pub color: String,
    pub enabled: bool,
    #[serde(default)]
    pub writable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_color: Option<String>,
}

impl CalendarInfo {
    pub fn shown_color(&self) -> &str {
        self.custom_color.as_deref().unwrap_or(&self.color)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub kind: ProviderKind,
    pub label: String,
    #[serde(default)]
    pub server_url: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub calendars: Vec<CalendarInfo>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Secret {
    pub refresh_token: Option<String>,
    pub access_token: Option<String>,
    pub expires_at: i64,
    pub password: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemePref {
    System,
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeekStart {
    System,
    Monday,
    Saturday,
    Sunday,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimeFormat {
    System,
    H24,
    H12,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClockMode {
    Off,
    Minutes,
    Seconds,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CalMode {
    #[default]
    Month,
    Week,
    Day,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub vk: u32,
}

impl Hotkey {
    pub fn label(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        for (on, name) in [(self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift"), (self.win, "Win")] {
            if on {
                parts.push(name.into());
            }
        }
        parts.push(match self.vk {
            0x30..=0x39 | 0x41..=0x5A => char::from_u32(self.vk).map(String::from).unwrap_or_default(),
            0x70..=0x87 => format!("F{}", self.vk - 0x6F),
            0x20 => "Space".into(),
            0x24 => "Home".into(),
            0x23 => "End".into(),
            0x2D => "Insert".into(),
            0xC0 => "`".into(),
            other => format!("0x{other:02X}"),
        });
        parts.join(" + ")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowGeom {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub language: Option<Lang>,
    pub theme: ThemePref,
    pub accent: Option<String>,
    pub clock: ClockMode,
    pub view_mode: CalMode,
    pub week_numbers: bool,
    pub week_start: WeekStart,
    pub time_format: TimeFormat,
    pub always_on_top: bool,
    pub show_in_taskbar: bool,
    pub close_to_tray: bool,
    pub start_hidden: bool,
    pub hotkey: Option<Hotkey>,
    pub replace_taskbar_clock: bool,
    pub notify_minutes: Option<u32>,
    pub calendar_alarms: bool,
    pub all_day_notice: bool,
    pub all_day_noticed: Option<chrono::NaiveDate>,
    #[serde(skip_serializing)]
    pub jitsi_server: String,
    pub jitsi_servers: String,
    pub meeting_hosts: String,
    pub last_calendar: Option<(String, String)>,
    pub sync_minutes: u32,
    pub agenda_days: u32,
    pub check_updates: bool,
    pub window: Option<WindowGeom>,
    pub google_client_id: String,
    pub google_client_secret: String,
    pub microsoft_client_id: String,
    pub accounts: Vec<Account>,
}

fn host_list(s: &str) -> Vec<String> {
    s.split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .map(crate::model::normalize_host)
        .filter(|h| !h.is_empty())
        .collect()
}

impl Config {
    pub fn meeting_host_list(&self) -> Vec<String> {
        let mut hosts = host_list(&self.jitsi_servers);
        hosts.extend(host_list(&self.meeting_hosts));
        hosts
    }

    pub fn jitsi_host_list(&self) -> Vec<String> {
        let hosts = host_list(&self.jitsi_servers);
        if hosts.is_empty() {
            vec!["meet.jit.si".into()]
        } else {
            hosts
        }
    }

    pub fn migrate(&mut self) {
        let old = crate::model::normalize_host(&std::mem::take(&mut self.jitsi_server));
        if !old.is_empty() && old != "meet.jit.si" && self.jitsi_servers.trim().is_empty() {
            self.jitsi_servers = old;
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: None,
            theme: ThemePref::System,
            accent: None,
            clock: ClockMode::Off,
            view_mode: CalMode::Month,
            week_numbers: false,
            week_start: WeekStart::System,
            time_format: TimeFormat::System,
            always_on_top: false,
            show_in_taskbar: false,
            close_to_tray: true,
            start_hidden: false,
            hotkey: Some(Hotkey { ctrl: false, alt: true, shift: false, win: true, vk: 0x43 }),
            replace_taskbar_clock: false,
            notify_minutes: Some(5),
            calendar_alarms: true,
            all_day_notice: true,
            all_day_noticed: None,
            jitsi_server: String::new(),
            jitsi_servers: String::new(),
            meeting_hosts: String::new(),
            last_calendar: None,
            sync_minutes: 10,
            agenda_days: 14,
            check_updates: true,
            window: None,
            google_client_id: String::new(),
            google_client_secret: String::new(),
            microsoft_client_id: String::new(),
            accounts: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ClientCreds {
    pub id: String,
    pub secret: String,
}

impl Config {
    pub fn google_creds(&self) -> ClientCreds {
        ClientCreds {
            id: pick(&self.google_client_id, option_env!("CW_GOOGLE_CLIENT_ID")),
            secret: pick(&self.google_client_secret, option_env!("CW_GOOGLE_CLIENT_SECRET")),
        }
    }

    pub fn microsoft_creds(&self) -> ClientCreds {
        ClientCreds {
            id: pick(&self.microsoft_client_id, option_env!("CW_MICROSOFT_CLIENT_ID")),
            secret: String::new(),
        }
    }
}

fn pick(user: &str, built_in: Option<&str>) -> String {
    let user = user.trim();
    if user.is_empty() {
        built_in.unwrap_or("").to_string()
    } else {
        user.to_string()
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Cache {
    pub events: HashMap<String, Vec<Event>>,
    #[serde(default)]
    pub synced_at: Option<chrono::DateTime<chrono::Local>>,
}

pub struct Store {
    pub config: Config,
    pub secrets: HashMap<String, Secret>,
}

pub fn dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("CalendarWidget")
}

fn read_json<T: DeserializeOwned>(name: &str) -> Option<T> {
    let path = dir().join(name);
    let bytes = std::fs::read(&path).ok()?;
    let body = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    match serde_json::from_slice(body) {
        Ok(v) => Some(v),
        Err(e) => {
            crate::applog::error!("{name} is invalid ({e}); moved aside as {name}.invalid, using defaults");
            let _ = std::fs::rename(&path, dir().join(format!("{name}.invalid")));
            None
        }
    }
}

fn write_atomic(name: &str, bytes: &[u8]) {
    let dir = dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let tmp = dir.join(format!("{name}.tmp"));
    if std::fs::write(&tmp, bytes).is_ok() {
        let _ = std::fs::rename(&tmp, dir.join(name));
    }
}

impl Store {
    pub fn load() -> Self {
        let mut config = read_json::<Config>("config.json").unwrap_or_default();
        config.migrate();
        let secrets = std::fs::read(dir().join("secrets.bin"))
            .ok()
            .and_then(|enc| platform::dpapi_unprotect(&enc))
            .and_then(|plain| serde_json::from_slice(&plain).ok())
            .unwrap_or_default();
        Self { config, secrets }
    }

    pub fn save_config(&self) {
        if let Ok(json) = serde_json::to_vec_pretty(&self.config) {
            write_atomic("config.json", &json);
        }
    }

    pub fn save_secrets(&self) {
        let Ok(json) = serde_json::to_vec(&self.secrets) else { return };
        if let Some(enc) = platform::dpapi_protect(&json) {
            write_atomic("secrets.bin", &enc);
        }
    }

    pub fn load_cache() -> Cache {
        read_json("cache.json").unwrap_or_default()
    }

    pub fn save_cache(cache: &Cache) {
        if let Ok(json) = serde_json::to_vec(cache) {
            write_atomic("cache.json", &json);
        }
    }
}

pub fn new_id() -> String {
    let mut buf = [0u8; 8];
    let _ = getrandom::getrandom(&mut buf);
    buf.iter().map(|b| format!("{b:02x}")).collect()
}
