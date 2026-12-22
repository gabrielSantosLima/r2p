#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod brand;
mod net;
mod norte;
mod qr;
mod tray;

use eframe::egui;

#[cfg(windows)]
enum InstanceLock {
    Acquired(SingleInstanceGuard),
    AlreadyRunning,
    Unavailable,
}

#[cfg(windows)]
struct SingleInstanceGuard {
    handle: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.handle);
        }
    }
}

#[cfg(windows)]
fn acquire_single_instance() -> InstanceLock {
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, MB_ICONINFORMATION, MB_OK, MessageBoxW, SW_RESTORE, SW_SHOW,
        SetForegroundWindow, ShowWindow,
    };
    let mutex_name: Vec<u16> = "Local\\r2p-host-single-instance"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let handle = unsafe { CreateMutexW(std::ptr::null(), 1, mutex_name.as_ptr()) };
    if handle.is_null() {
        return InstanceLock::Unavailable;
    }
    if unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
        return InstanceLock::Acquired(SingleInstanceGuard { handle });
    }
    unsafe {
        CloseHandle(handle);
    }
    let title: Vec<u16> = "r2p Host"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let window = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
    if !window.is_null() {
        unsafe {
            ShowWindow(window, SW_SHOW);
            ShowWindow(window, SW_RESTORE);
            SetForegroundWindow(window);
        }
    } else {
        let text: Vec<u16> = "r2p Host is already running. Open it from the notification area (tray)."
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONINFORMATION,
            );
        }
    }
    InstanceLock::AlreadyRunning
}

fn main() -> eframe::Result {
    let _log_guard = match r2p_core::logging::init(Some(&r2p_core::paths::log_dir())) {
        Ok(guard) => guard,
        Err(err) => {
            eprintln!("r2p host: {err}");
            None
        }
    };

    #[cfg(windows)]
    let _instance_guard = match acquire_single_instance() {
        InstanceLock::Acquired(guard) => Some(guard),
        InstanceLock::AlreadyRunning => {
            tracing::info!(event = "host_already_running");
            return Ok(());
        }
        InstanceLock::Unavailable => None,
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
