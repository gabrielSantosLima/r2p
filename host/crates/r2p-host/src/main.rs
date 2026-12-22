#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod brand;
mod net;
mod norte;
mod qr;
mod tray;

use eframe::egui;

fn main() -> eframe::Result {
    let _log_guard = match r2p_core::logging::init(Some(&r2p_core::paths::log_dir())) {
        Ok(guard) => guard,
        Err(err) => {
            eprintln!("r2p host: {err}");
            None
        }
    };

    let store = r2p_core::ConfigStore::new(r2p_core::paths::default_config_path());
    let config = match store.load() {
        Ok(config) => config,
        Err(err) => {
            tracing::error!(event = "config_load_error", error = %err, "using default host config");
            r2p_core::HostConfig::default()
        }
    };

    tracing::info!(
        event = "host_start",
        version = r2p_core::HOST_VERSION,
        protocol = r2p_protocol::PROTOCOL_MAJOR,
        config = %store.path().display(),
        "starting r2p host shell"
    );

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("r2p Host")
            .with_inner_size([1040.0, 680.0])
            .with_min_inner_size([820.0, 560.0])
            .with_icon(brand::icon_data(64)),
        ..Default::default()
    };

    let result = eframe::run_native(
        "r2p Host",
        native_options,
        Box::new(move |cc| Ok(Box::new(app::HostApp::new(cc, config, store)))),
    );

    if let Err(err) = &result {
        tracing::error!(event = "host_exit_error", error = %err, "host exited with error");
    }

    result
}
