use crate::{icon, platform};
use chrono::{DateTime, Duration, Utc};
use std::collections::{HashSet, VecDeque};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Arc;
use windows::core::{IInspectable, Interface, Ref, HSTRING};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{ToastActivatedEventArgs, ToastNotification, ToastNotificationManager};

pub const AUMID: &str = "CalendarWidget";

#[derive(Clone, Debug)]
pub struct Reminder {
    pub id: String,
    pub title: String,
    pub body: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub join_url: Option<String>,
}

enum Cmd {
    Update { reminders: Vec<Reminder>, lead: Option<Duration>, join_label: String },
    Show(Reminder, String),
}

pub struct Notifier {
    tx: Sender<Cmd>,
}

impl Notifier {
    pub fn spawn(on_open: impl Fn(String) + Send + Sync + 'static) -> Self {
        let (tx, rx) = channel::<Cmd>();
        let on_open: Arc<dyn Fn(String) + Send + Sync> = Arc::new(on_open);
        std::thread::Builder::new()
            .name("notifications".into())
            .spawn(move || {
                unsafe {
                    let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);
                }
                register_app();
                let mut reminders: Vec<Reminder> = Vec::new();
                let mut lead: Option<Duration> = None;
                let mut join_label = String::from("Join");
                let mut notified: HashSet<(String, i64)> = HashSet::new();
                let mut alive: VecDeque<ToastNotification> = VecDeque::new();

                loop {
                    let now = Utc::now();
                    let mut next = now + Duration::seconds(60);
                    if let Some(lead) = lead {
                        for r in &reminders {
                            let key = (r.id.clone(), r.start.timestamp());
                            if notified.contains(&key) {
                                continue;
                            }
                            let due = r.start - lead;
                            if due <= now {
                                if now < r.end && now - due < Duration::minutes(10) {
                                    match show(r, &join_label, on_open.clone()) {
                                        Ok(t) => alive.push_back(t),
                                        Err(e) => crate::applog::warning!("notification failed: {e}"),
                                    }
                                }
                                notified.insert(key);
                            } else {
                                next = next.min(due);
                            }
                        }
                    }
                    while alive.len() > 50 {
                        alive.pop_front();
                    }
                    let wait = (next - Utc::now()).to_std().unwrap_or(std::time::Duration::from_millis(200));
                    match rx.recv_timeout(wait) {
                        Ok(Cmd::Update { reminders: r, lead: l, join_label: j }) => {
                            reminders = r;
                            lead = l;
                            join_label = j;
                        }
                        Ok(Cmd::Show(r, j)) => {
                            match show(&r, &j, on_open.clone()) {
                                Ok(t) => alive.push_back(t),
                                Err(e) => crate::applog::warning!("notification failed: {e}"),
                            }
                        }
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
            })
            .ok();
        Self { tx }
    }

    pub fn update(&self, reminders: Vec<Reminder>, lead: Option<Duration>, join_label: &str) {
        let _ = self.tx.send(Cmd::Update { reminders, lead, join_label: join_label.to_string() });
    }

    pub fn show_now(&self, reminder: Reminder, join_label: &str) {
        let _ = self.tx.send(Cmd::Show(reminder, join_label.to_string()));
    }
}

fn register_app() {
    let dir = std::env::var_os("APPDATA").map(std::path::PathBuf::from).unwrap_or_default().join("CalendarWidget");
    let _ = std::fs::create_dir_all(&dir);
    let icon_path = dir.join("icon.png");
    if let Some(png) = icon::png(128) {
        let _ = std::fs::write(&icon_path, png);
    }
    let key = format!(r"Software\Classes\AppUserModelId\{AUMID}");
    platform::reg_set_string(&key, "DisplayName", platform::WINDOW_TITLE);
    platform::reg_set_string(&key, "IconUri", &icon_path.to_string_lossy());
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

fn show(r: &Reminder, join_label: &str, on_open: Arc<dyn Fn(String) + Send + Sync>) -> windows::core::Result<ToastNotification> {
    let actions = match &r.join_url {
        Some(url) => format!(
            r#"<actions><action content="{}" arguments="join|{}" activationType="foreground"/></actions>"#,
            xml_escape(join_label),
            xml_escape(url)
        ),
        None => String::new(),
    };
    let xml = format!(
        r#"<toast launch="open|{}" duration="long"><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual>{}<audio src="ms-winsoundevent:Notification.Reminder"/></toast>"#,
        xml_escape(&r.id),
        xml_escape(&r.title),
        xml_escape(&r.body),
        actions
    );
    let doc = XmlDocument::new()?;
    doc.LoadXml(&HSTRING::from(xml))?;
    let toast = ToastNotification::CreateToastNotification(&doc)?;
    toast.Activated(&TypedEventHandler::new(move |_: Ref<ToastNotification>, args: Ref<IInspectable>| {
        if let Ok(args) = args.ok() {
            if let Ok(args) = args.cast::<ToastActivatedEventArgs>() {
                let arg = args.Arguments()?.to_string();
                match arg.split_once('|') {
                    Some(("join", url)) => platform::open_url(url),
                    Some(("open", id)) => on_open(id.to_string()),
                    _ => {}
                }
            }
        }
        Ok(())
    }))?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID))?.Show(&toast)?;
    Ok(toast)
}
