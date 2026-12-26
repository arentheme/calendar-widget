#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod applog;
mod backup;
mod config;
mod guide;
mod holidays;
mod i18n;
mod ical;
mod icon;
mod model;
mod net;
mod notify;
mod oauth;
mod platform;
mod providers;
mod shell;
mod sync;
mod theme;
mod tray;
mod update;

use eframe::{egui, egui_wgpu, wgpu};
use std::sync::Arc;

const MIN_SIZE: [f32; 2] = [300.0, 420.0];

fn main() -> eframe::Result<()> {
    if !platform::acquire_single_instance() {
        return Ok(());
    }

    let hidden = std::env::args().any(|a| a == "--hidden");
    applog::install_panic_hook();
    applog::info!("start: version {}, {}", env!("CARGO_PKG_VERSION"), if hidden { "in tray" } else { "window" });
    platform::set_app_id(notify::AUMID);

    let store = config::Store::load();
    let cfg = &store.config;

    let (wl, wt, wr, wb) = platform::work_area_points();
    let (pos, size) = match cfg.window {
        Some(g) if g.x < wr - 40.0 && g.y < wb - 40.0 && g.x + g.w > wl + 40.0 && g.y > wt - 20.0 => {
            (egui::pos2(g.x, g.y), [g.w.max(MIN_SIZE[0]), g.h.max(MIN_SIZE[1])])
        }
        _ => {
            let (x, y, w, h) = platform::default_window_rect(app::DEFAULT_SIZE[0], app::DEFAULT_SIZE[1]);
            (egui::pos2(x, y), [w, h])
        }
    };

    let viewport = egui::ViewportBuilder::default()
        .with_title(platform::WINDOW_TITLE)
        .with_app_id("CalendarWidget")
        .with_inner_size(size)
        .with_min_inner_size(MIN_SIZE)
        .with_position(pos)
        .with_decorations(false)
        .with_resizable(true)
        .with_taskbar(cfg.show_in_taskbar)
        .with_window_level(if cfg.always_on_top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal })
        .with_visible(!hidden)
        .with_icon(Arc::new(egui::IconData { rgba: icon::rgba(64), width: 64, height: 64 }));

    let wgpu_options = egui_wgpu::WgpuConfiguration {
        present_mode: wgpu::PresentMode::AutoVsync,
        desired_maximum_frame_latency: Some(1),
        wgpu_setup: egui_wgpu::WgpuSetup::CreateNew(egui_wgpu::WgpuSetupCreateNew {
            instance_descriptor: wgpu::InstanceDescriptor { backends: wgpu::Backends::DX12, ..Default::default() },
            power_preference: wgpu::PowerPreference::LowPower,
            device_descriptor: Arc::new(|_| wgpu::DeviceDescriptor {
                label: Some("calendar device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits { max_texture_dimension_2d: 8192, ..wgpu::Limits::default() },
                memory_hints: wgpu::MemoryHints::MemoryUsage,
            }),
            ..Default::default()
        }),
        ..Default::default()
    };

    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        wgpu_options,
        vsync: true,
        centered: false,
        ..Default::default()
    };

    eframe::run_native(
        platform::WINDOW_TITLE,
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, store, hidden)))),
    )
}
