use crate::i18n::{tr, Lang, T};
use crate::{icon, platform};
use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub enum TrayCmd {
    Refresh,
    Settings,
}

pub struct Tray {
    _icon: TrayIcon,
    show: MenuItem,
    refresh: MenuItem,
    settings: MenuItem,
    quit: MenuItem,
}

impl Tray {
    pub fn new(lang: Lang, hwnd: isize, ctx: egui::Context, tx: Sender<TrayCmd>, quitting: Arc<AtomicBool>) -> Option<Self> {
        let show = MenuItem::new(tr(lang, T::ShowHide), true, None);
        let refresh = MenuItem::new(tr(lang, T::Refresh), true, None);
        let settings = MenuItem::new(tr(lang, T::Settings), true, None);
        let quit = MenuItem::new(tr(lang, T::Quit), true, None);
        let menu = Menu::new();
        menu.append(&show).ok()?;
        menu.append(&refresh).ok()?;
        menu.append(&settings).ok()?;
        menu.append(&PredefinedMenuItem::separator()).ok()?;
        menu.append(&quit).ok()?;

        let icon = tray_icon::Icon::from_rgba(icon::rgba(32), 32, 32).ok()?;
        let tray = TrayIconBuilder::new()
            .with_icon(icon)
            .with_tooltip(platform::WINDOW_TITLE)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .ok()?;

        let click_ctx = ctx.clone();
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                platform::toggle_window(hwnd);
                click_ctx.request_repaint();
            }
        }));

        let ids = (show.id().clone(), refresh.id().clone(), settings.id().clone(), quit.id().clone());
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let id = event.id();
            if *id == ids.0 {
                platform::toggle_window(hwnd);
            } else if *id == ids.1 {
                let _ = tx.send(TrayCmd::Refresh);
            } else if *id == ids.2 {
                platform::show_window(hwnd);
                let _ = tx.send(TrayCmd::Settings);
            } else if *id == ids.3 {
                quitting.store(true, Ordering::SeqCst);
                platform::post_close(hwnd);
                std::thread::spawn(|| {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                    std::process::exit(0);
                });
            }
            ctx.request_repaint();
        }));

        Some(Self { _icon: tray, show, refresh, settings, quit })
    }

    pub fn set_lang(&self, lang: Lang) {
        self.show.set_text(tr(lang, T::ShowHide));
        self.refresh.set_text(tr(lang, T::Refresh));
        self.settings.set_text(tr(lang, T::Settings));
        self.quit.set_text(tr(lang, T::Quit));
    }
}
