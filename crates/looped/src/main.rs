// Installed, it opens without a terminal: what it would have written there is in a file.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs::{File, create_dir_all, rename};
use std::path::Path;
use std::sync::{Arc, Mutex};

use looped::{
    app::{App, MIN_WINDOW_SIZE, WINDOW_SIZE},
    audio::system::SystemAudio,
    console::system::SystemMidi,
    desktop::SystemDesktop,
    library::Places,
    recorder::SystemDisk,
    updates::{GithubUpdates, answer_the_installer},
};
use tracing::Level;
use tracing_subscriber::{
    Layer, filter::Targets, fmt, layer::SubscriberExt, util::SubscriberInitExt,
};

fn main() -> eframe::Result {
    answer_the_installer();
    let places = Places::of_this_computer();
    start_log(&places.data);
    let icon = include_bytes!("../icon/looped.png");
    let icon = eframe::icon_data::from_png_bytes(icon).expect("our own icon");
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_icon(icon)
            .with_inner_size(WINDOW_SIZE)
            .with_min_inner_size(MIN_WINDOW_SIZE),
        // Where the window was.
        persistence_path: Some(places.data.join("window.ron")),
        ..Default::default()
    };
    eframe::run_native(
        "looped",
        options,
        Box::new(|creation| {
            Ok(Box::new(App::new(
                &creation.egui_ctx,
                Box::new(SystemAudio),
                Box::new(SystemDesktop),
                Box::new(SystemMidi),
                Arc::new(SystemDisk::of_this_computer()),
                Arc::new(GithubUpdates::of_this_program()),
                places,
            )))
        }),
    )
}

/// To the terminal in development builds, otherwise to `looped.log`. The log of the time before
/// is kept beside it: after a crash the program is often opened again before looking.
fn start_log(folder: &Path) {
    // The graphics library is very chatty: only its errors matter here.
    let filter = Targets::new()
        .with_default(Level::WARN)
        .with_target("wgpu_hal", Level::ERROR)
        .with_target("looped", Level::INFO);
    let output = if cfg!(debug_assertions) {
        fmt::layer().boxed()
    } else {
        let path = folder.join("looped.log");
        let _ = create_dir_all(folder);
        let _ = rename(&path, folder.join("looped.old.log"));
        let Ok(file) = File::create(path) else {
            // The music matters more.
            return;
        };
        let layer = fmt::layer().with_ansi(false).with_writer(Mutex::new(file));
        layer.boxed()
    };
    tracing_subscriber::registry()
        .with(output)
        .with(filter)
        .init();
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        tracing::error!("{panic}");
        usual(panic);
    }));
}
