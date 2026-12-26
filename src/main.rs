// no console window behind the player on Windows
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod audio;
mod design;
mod icon_data;
mod media;
mod defaults;
mod matching;
mod mpv;
mod subtitles;
mod theme;
mod tray;
mod notice;
mod opensubtitles;
mod platform;
mod i18n;
mod macmenu;
mod update;
mod video;

use std::path::PathBuf;

fn main() -> eframe::Result {
    let mut screenshot: Option<PathBuf> = None;
    let mut figma_scale = false;
    let mut start: Option<String> = None;
    let mut files: Vec<String> = Vec::new();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--screenshot" if i + 1 < args.len() => {
                screenshot = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            // Lay out a 1920×1080-point window at one pixel per point, the
            // size of the Figma frames, for side-by-side comparison.
            "--figma-size" => {
                figma_scale = true;
                i += 1;
            }
            "--start" if i + 1 < args.len() => {
                start = Some(args[i + 1].clone());
                i += 2;
            }
            "--version" | "-V" => {
                println!("Velic {}", platform::VERSION);
                return Ok(());
            }
            "--help" | "-h" => {
                println!(
                    "Velic\n\nUsage: velic [MEDIA ...] [--screenshot FILE.png] [--figma-size] [--start VIEW]\n\n  --screenshot FILE.png  draw the window offscreen-ish for 120 frames,\n                         save a PNG and exit without taking focus"
                );
                return Ok(());
            }
            other => {
                files.push(other.to_string());
                i += 1;
            }
        }
    }

    if screenshot.is_none() && app::send_to_running_instance(&files) {
        return Ok(());
    }

    #[cfg_attr(target_os = "linux", allow(unused_mut))]
    let mut native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(if figma_scale { [960.0, 540.0] } else { [1280.0, 760.0] })
            .with_min_inner_size([720.0, 420.0])
            .with_title("Velic")
            .with_app_id("velic")
            .with_icon(window_icon())
            .with_decorations(false)
            .with_active(screenshot.is_none()),
        ..Default::default()
    };

    #[cfg(target_os = "macos")]
    {
        native_options.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            // Never pull the user out of whatever they are doing.
            builder.with_activate_ignoring_other_apps(false);
        }));
    }
    #[cfg(target_os = "windows")]
    {
        if screenshot.is_some() {
            native_options.viewport = native_options
                .viewport
                .with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    // Finder "open" events that arrive while the app launches
    tray::install_open_handler(None);
    let shown = screenshot.is_none();
    let result = eframe::run_native(
        "Velic",
        native_options,
        Box::new(move |cc| {
            platform::style_window(cc);
            if figma_scale {
                cc.egui_ctx.set_zoom_factor(0.5);
            }
            let mut app = app::VelicApp::new(cc, screenshot, files);
            if let Some(view) = start {
                app.start_view(&view);
            }
            Ok(Box::new(app))
        }),
    );
    if let (Err(e), true) = (&result, shown && !platform::MAC) {
        // without this the player would just not appear
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Velic couldn't start")
            .set_description(format!("Velic draws with OpenGL 2 or newer, which this computer's graphics driver didn't offer. Updating the driver usually helps.\n\n{e}"))
            .show();
    }
    result
}

/// The window's icon on Windows and Linux (the Mac takes it from the app).
fn window_icon() -> egui::IconData {
    if platform::MAC {
        return egui::IconData::default();
    }
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/app/velic.png")).unwrap_or_default()
}
