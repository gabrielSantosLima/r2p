//! Windows virtual gamepad backend: spawns the elevated HIDMaestro helper over
//! UAC on demand and talks to it through a local named pipe using JSON lines.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command as ProcessCommand, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use r2p_core::gamepad::GamepadState;
use serde::{Deserialize, Serialize};

#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;
#[cfg(windows)]
use std::os::windows::io::AsRawHandle;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_BROKEN_PIPE, ERROR_PIPE_NOT_CONNECTED, GetLastError,
};
#[cfg(windows)]
use windows_sys::Win32::System::Pipes::PeekNamedPipe;
#[cfg(windows)]
use windows_sys::Win32::System::Services::{
    CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatus, SC_MANAGER_CONNECT,
    SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_START, SERVICE_STATUS, StartServiceW,
};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
#[cfg(windows)]
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

#[cfg(windows)]
const WAIT_TIMEOUT: u32 = 0x102;

/// Windows service name used by the privileged gamepad backend.
pub const SERVICE_NAME: &str = "r2p-gamepad";
/// Named pipe exposed by the privileged gamepad service.
pub const SERVICE_PIPE_NAME: &str = "r2p-gamepad-service";
#[cfg(windows)]
const SERVICE_PIPE_PATH: &str = r"\\.\pipe\r2p-gamepad-service";

/// Events emitted by the gamepad helper process.
#[derive(Debug, Clone, PartialEq)]
pub enum GamepadEvent {
    Hello { physical_mask: u8 },
    SlotReady { slot: u8 },
    SlotRemoved { slot: u8 },
    Rumble { slot: u8, left: f32, right: f32 },
    Error { slot: Option<u8>, message: String },
    HelperExited,
}

/// Snapshot of the virtual gamepad backend shown in the host UI.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GamepadStatus {
    pub helper_running: bool,
    pub service_mode: bool,
    pub installing_service: bool,
    pub physical_mask: u8,
    pub controllers: Vec<u8>,
    pub error: Option<String>,
}

/// Port used by the host server to drive virtual gamepads.
pub trait GamepadBackend: Send + Sync {
    fn ensure_slot(&self, slot: u8);
    fn submit(&self, slot: u8, state: GamepadState);
    fn reset(&self, slot: u8);
    fn remove_slot(&self, slot: u8);
    fn restart(&self);
    fn install_service(&self);
    fn status(&self) -> GamepadStatus;
}

enum Command {
    Ensure(u8),
    Submit(u8, GamepadState),
    Reset(u8),
    Remove(u8),
    Restart,
    InstallService,
    Stop,
}

#[derive(Serialize)]
struct StateLine<'a> {
    cmd: &'a str,
    slot: u8,
    buttons: u32,
    dpad: u32,
    lx: f32,
    ly: f32,
    rx: f32,
    ry: f32,
    lt: f32,
    rt: f32,
}

#[derive(Deserialize)]
struct HelperEvent {
    event: String,
    #[serde(default)]
    slot: Option<u8>,
    #[serde(default)]
    physical_mask: Option<u8>,
    #[serde(default)]
    left: Option<f32>,
    #[serde(default)]
    right: Option<f32>,
    #[serde(default)]
    message: Option<String>,
}

struct Shared {
    status: Mutex<GamepadStatus>,
    connected: AtomicBool,
    on_event: Arc<dyn Fn(GamepadEvent) + Send + Sync>,
}

impl Shared {
    fn update_status(&self, update: impl FnOnce(&mut GamepadStatus)) {
        if let Ok(mut guard) = self.status.lock() {
            update(&mut guard);
        }
    }

    fn emit(&self, event: GamepadEvent) {
        (self.on_event)(event);
    }
}

/// Handle to the background gamepad worker.
pub struct GamepadService {
    commands: mpsc::Sender<Command>,
    shared: Arc<Shared>,
    join: Mutex<Option<JoinHandle<()>>>,
}

impl GamepadService {
    pub fn start(on_event: impl Fn(GamepadEvent) + Send + Sync + 'static) -> Self {
        let shared = Arc::new(Shared {
            status: Mutex::new(GamepadStatus::default()),
            connected: AtomicBool::new(false),
            on_event: Arc::new(on_event),
        });
        let (commands, command_rx) = mpsc::channel();
        let worker_shared = Arc::clone(&shared);
        let join = thread::Builder::new()
            .name("r2p-gamepad".to_owned())
            .spawn(move || run_worker(command_rx, worker_shared))
            .ok();
        Self {
            commands,
            shared,
            join: Mutex::new(join),
        }
    }

    pub fn stop(&self) {
        let _ = self.commands.send(Command::Stop);
        if let Ok(mut guard) = self.join.lock()
            && let Some(join) = guard.take()
        {
            let _ = join.join();
        }
    }
}

impl Drop for GamepadService {
    fn drop(&mut self) {
        self.stop();
    }
}

impl GamepadBackend for GamepadService {
    fn ensure_slot(&self, slot: u8) {
        let _ = self.commands.send(Command::Ensure(slot));
    }

    fn submit(&self, slot: u8, state: GamepadState) {
        let _ = self.commands.send(Command::Submit(slot, state.clamped()));
    }

    fn reset(&self, slot: u8) {
        let _ = self.commands.send(Command::Reset(slot));
    }

    fn remove_slot(&self, slot: u8) {
        let _ = self.commands.send(Command::Remove(slot));
    }

    fn restart(&self) {
        let _ = self.commands.send(Command::Restart);
    }

    fn install_service(&self) {
        let _ = self.commands.send(Command::InstallService);
    }

    fn status(&self) -> GamepadStatus {
        self.shared
            .status
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }
}

struct Connection {
    writer: File,
    pending: Vec<u8>,
    service_mode: bool,
}

impl Connection {
    fn send_line(&mut self, line: &str) -> bool {
        if self.writer.write_all(line.as_bytes()).is_err() {
            return false;
        }
        self.writer.write_all(b"\n").is_ok()
    }

    /// Reads complete helper lines without blocking and returns whether the
    /// pipe is still alive.
    fn poll_lines(&mut self, shared: &Shared) -> bool {
        loop {
            let mut available: u32 = 0;
            let peeked = unsafe {
                PeekNamedPipe(
                    self.writer.as_raw_handle() as _,
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null_mut(),
                    &mut available,
                    std::ptr::null_mut(),
                )
            };
            if peeked == 0 {
                let error = unsafe { GetLastError() };
                return error != ERROR_BROKEN_PIPE && error != ERROR_PIPE_NOT_CONNECTED;
            }
            if available == 0 {
                break;
            }
            let mut buffer = [0u8; 4096];
            let to_read = (available as usize).min(buffer.len());
            match self.writer.read(&mut buffer[..to_read]) {
                Ok(0) => return false,
                Ok(read) => {
                    self.pending.extend_from_slice(&buffer[..read]);
                    while let Some(index) = self.pending.iter().position(|byte| *byte == b'\n') {
                        let line: Vec<u8> = self.pending.drain(..=index).collect();
                        let text = String::from_utf8_lossy(&line);
                        let trimmed = text.trim();
                        if !trimmed.is_empty() {
                            handle_helper_line(trimmed, shared);
                        }
                    }
                }
                Err(_) => return false,
            }
        }
        true
    }
}

fn run_worker(commands: mpsc::Receiver<Command>, shared: Arc<Shared>) {
    let mut connection: Option<Connection> = None;
    let mut desired: BTreeMap<u8, GamepadState> = BTreeMap::new();
    let mut created: BTreeSet<u8> = BTreeSet::new();
    let mut sent: BTreeMap<u8, GamepadState> = BTreeMap::new();
    let mut need_connect = false;
    let mut try_service = true;

    loop {
        let mut batch = Vec::new();
        match commands.recv_timeout(Duration::from_millis(8)) {
            Ok(command) => batch.push(command),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        while let Ok(command) = commands.try_recv() {
            batch.push(command);
        }

        let mut stop = false;
        let mut removed = Vec::new();
        for command in batch {
            match command {
                Command::Ensure(slot) => {
                    if (1..=4).contains(&slot) {
                        desired.entry(slot).or_default();
                        need_connect = true;
                    }
                }
                Command::Submit(slot, state) => {
                    if let Some(current) = desired.get_mut(&slot) {
                        *current = state;
                    }
                }
                Command::Reset(slot) => {
                    if let Some(current) = desired.get_mut(&slot) {
                        *current = GamepadState::default();
                    }
                }
                Command::Remove(slot) => {
                    desired.remove(&slot);
                    created.remove(&slot);
                    sent.remove(&slot);
                    removed.push(slot);
                }
                Command::Restart => {
                    let was_service = connection
                        .as_ref()
                        .map(|conn| conn.service_mode)
                        .unwrap_or(false);
                    if let Some(mut conn) = connection.take() {
                        let _ = conn.send_line(r#"{"cmd":"stop"}"#);
                    }
                    created.clear();
                    sent.clear();
                    shared.connected.store(false, Ordering::Relaxed);
                    shared.update_status(|status| {
                        status.helper_running = false;
                        status.service_mode = false;
                        status.controllers.clear();
                        status.error = None;
                    });
                    need_connect = !desired.is_empty();
                    if was_service {
                        try_service = true;
                    }
                }
                Command::InstallService => {
                    if let Some(mut conn) = connection.take() {
                        let _ = conn.send_line(r#"{"cmd":"stop"}"#);
                    }
                    created.clear();
                    sent.clear();
                    shared.connected.store(false, Ordering::Relaxed);
                    shared.update_status(|status| {
                        status.helper_running = false;
                        status.service_mode = false;
                        status.installing_service = true;
                        status.controllers.clear();
                        status.error = None;
                    });
                    match install_service() {
                        Ok(()) => {
                            tracing::info!(event = "gamepad_service_installed");
                            shared.update_status(|status| status.installing_service = false);
                            if let Some(conn) = try_connect_service(Duration::from_secs(5)) {
                                shared.connected.store(true, Ordering::Relaxed);
                                shared.update_status(|status| {
                                    status.helper_running = true;
                                    status.service_mode = true;
                                    status.error = None;
                                });
                                connection = Some(conn);
                                need_connect = false;
                            } else {
                                try_service = true;
                                need_connect = !desired.is_empty();
                            }
                        }
                        Err(message) => {
                            tracing::warn!(
                                event = "gamepad_service_install_failed",
                                error = %message
                            );
                            shared.update_status(|status| {
                                status.installing_service = false;
                                status.error = Some(message.clone());
                            });
                            shared.emit(GamepadEvent::Error {
                                slot: None,
                                message,
                            });
                            need_connect = !desired.is_empty();
                        }
                    }
                }
                Command::Stop => {
                    stop = true;
                }
            }
        }

        if stop {
            if let Some(mut conn) = connection.take() {
                let _ = conn.send_line(r#"{"cmd":"stop"}"#);
            }
            shared.connected.store(false, Ordering::Relaxed);
            shared.update_status(|status| {
                status.helper_running = false;
                status.service_mode = false;
                status.controllers.clear();
            });
            break;
        }

        if connection.is_none() && try_service && !use_on_demand_override() {
            try_service = false;
            if let Some(conn) = try_connect_service(Duration::from_secs(1)) {
                tracing::info!(event = "gamepad_service_connected");
                shared.connected.store(true, Ordering::Relaxed);
                shared.update_status(|status| {
                    status.helper_running = true;
                    status.service_mode = true;
                    status.error = None;
                });
                connection = Some(conn);
            }
        }

        if connection.is_none() && need_connect && !desired.is_empty() {
            match connect_backend(&shared) {
                Ok(conn) => {
                    let service = conn.service_mode;
                    tracing::info!(
                        event = if service { "gamepad_service_connected" } else { "gamepad_helper_connected" },
                        slots = ?desired.keys().collect::<Vec<_>>()
                    );
                    connection = Some(conn);
                    need_connect = false;
                }
                Err(message) => {
                    need_connect = false;
                    tracing::warn!(event = "gamepad_helper_connect_failed", error = %message);
                    shared.update_status(|status| {
                        status.helper_running = false;
                        status.service_mode = false;
                        status.error = Some(message.clone());
                    });
                    shared.emit(GamepadEvent::Error {
                        slot: None,
                        message,
                    });
                    continue;
                }
            }
        }

        let Some(conn) = connection.as_mut() else {
            continue;
        };
        let service_connection = conn.service_mode;
        if !conn.poll_lines(&shared) {
            connection = None;
            created.clear();
            sent.clear();
            let was_connected = shared.connected.swap(false, Ordering::Relaxed);
            shared.update_status(|status| {
                status.helper_running = false;
                status.service_mode = false;
                status.controllers.clear();
                if service_connection {
                    status.error = Some("gamepad service connection lost".to_owned());
                }
            });
            if was_connected {
                tracing::info!(
                    event = if service_connection {
                        "gamepad_service_disconnected"
                    } else {
                        "gamepad_helper_exited"
                    }
                );
                shared.emit(GamepadEvent::HelperExited);
            }
            if service_connection {
                try_service = true;
            }
            continue;
        }

        let mut alive = true;
        for slot in removed {
            alive &= conn.send_line(&format!(r#"{{"cmd":"remove","slot":{slot}}}"#));
        }
        for &slot in desired.keys() {
            if !created.contains(&slot) {
                alive &= conn.send_line(&format!(r#"{{"cmd":"create","slot":{slot}}}"#));
                created.insert(slot);
            }
        }
        for (&slot, state) in &desired {
            if sent.get(&slot) != Some(state) {
                let line = serde_json::to_string(&StateLine {
                    cmd: "state",
                    slot,
                    buttons: state.buttons,
                    dpad: state.dpad,
                    lx: state.left_x,
                    ly: state.left_y,
                    rx: state.right_x,
                    ry: state.right_y,
                    lt: state.left_trigger,
                    rt: state.right_trigger,
                });
                if let Ok(line) = line {
                    alive &= conn.send_line(&line);
                }
                sent.insert(slot, *state);
            }
        }
        if !alive {
            tracing::warn!(event = "gamepad_helper_write_failed");
            connection = None;
            created.clear();
            sent.clear();
            let was_connected = shared.connected.swap(false, Ordering::Relaxed);
            shared.update_status(|status| {
                status.helper_running = false;
                status.service_mode = false;
                status.controllers.clear();
                status.error = Some("gamepad helper connection lost".to_owned());
            });
            if was_connected {
                shared.emit(GamepadEvent::HelperExited);
            }
            if service_connection {
                try_service = true;
            }
        } else if desired.is_empty() && !service_connection {
            tracing::info!(event = "gamepad_helper_idle_stop");
            if let Some(mut conn) = connection.take() {
                let _ = conn.send_line(r#"{"cmd":"stop"}"#);
            }
            created.clear();
            sent.clear();
            let was_connected = shared.connected.swap(false, Ordering::Relaxed);
            shared.update_status(|status| {
                status.helper_running = false;
                status.service_mode = false;
                status.controllers.clear();
            });
            if was_connected {
                shared.emit(GamepadEvent::HelperExited);
            }
        }
    }
}

fn use_on_demand_override() -> bool {
    std::env::var_os("R2P_GAMEPAD_HELPER").is_some()
        || std::env::var("R2P_GAMEPAD_NO_ELEVATE").as_deref() == Ok("1")
}

fn connect_backend(shared: &Arc<Shared>) -> Result<Connection, String> {
    if use_on_demand_override() {
        return connect_on_demand_helper(shared);
    }
    if let Some(conn) = try_connect_service(Duration::from_secs(2)) {
        shared.connected.store(true, Ordering::Relaxed);
        shared.update_status(|status| {
            status.helper_running = true;
            status.service_mode = true;
            status.error = None;
        });
        return Ok(conn);
    }
    if service_installed() {
        if try_start_service()
            && let Some(conn) = try_connect_service(Duration::from_secs(3))
        {
            shared.connected.store(true, Ordering::Relaxed);
            shared.update_status(|status| {
                status.helper_running = true;
                status.service_mode = true;
                status.error = None;
            });
            return Ok(conn);
        }
        return Err(
            "gamepad service is installed but not running; restart it or reinstall it from the host"
                .to_owned(),
        );
    }
    connect_on_demand_helper(shared)
}

#[cfg(windows)]
fn try_connect_service(timeout: Duration) -> Option<Connection> {
    let deadline = Instant::now() + timeout;
    loop {
        match OpenOptions::new()
            .read(true)
            .write(true)
            .open(SERVICE_PIPE_PATH)
        {
            Ok(file) => {
                return Some(Connection {
                    writer: file,
                    pending: Vec::new(),
                    service_mode: true,
                });
            }
            Err(_) => {
                if Instant::now() >= deadline {
                    return None;
                }
                thread::sleep(Duration::from_millis(50));
            }
        }
    }
}

#[cfg(not(windows))]
fn try_connect_service(_timeout: Duration) -> Option<Connection> {
    None
}

#[cfg(windows)]
fn service_installed() -> bool {
    let scm = unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT) };
    if scm.is_null() {
        return false;
    }
    let name = wide(SERVICE_NAME);
    let service = unsafe { OpenServiceW(scm, name.as_ptr(), SERVICE_QUERY_STATUS) };
    unsafe {
        CloseServiceHandle(scm);
    }
    if service.is_null() {
        return false;
    }
    unsafe {
        CloseServiceHandle(service);
    }
    true
}

#[cfg(not(windows))]
fn service_installed() -> bool {
    false
}

#[cfg(windows)]
fn try_start_service() -> bool {
    let scm = unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT) };
    if scm.is_null() {
        return false;
    }
    let name = wide(SERVICE_NAME);
    let service = unsafe {
        OpenServiceW(
            scm,
            name.as_ptr(),
            SERVICE_START | SERVICE_QUERY_STATUS,
        )
    };
    unsafe {
        CloseServiceHandle(scm);
    }
    if service.is_null() {
        return false;
    }
    let started = unsafe { StartServiceW(service, 0, std::ptr::null()) };
    let start_error = if started == 0 {
        unsafe { GetLastError() }
    } else {
        0
    };
    if start_error != 0 && start_error != 1056 {
        unsafe {
            CloseServiceHandle(service);
        }
        return false;
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut running = false;
    loop {
        let mut status = SERVICE_STATUS::default();
        let ok = unsafe { QueryServiceStatus(service, &mut status) };
        if ok != 0 && status.dwCurrentState == SERVICE_RUNNING {
            running = true;
            break;
        }
        if Instant::now() >= deadline {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    unsafe {
        CloseServiceHandle(service);
    }
    running
}

#[cfg(not(windows))]
fn try_start_service() -> bool {
    false
}

#[cfg(windows)]
fn install_service() -> Result<(), String> {
    let helper = resolve_helper_path()?;
    let dotnet = resolve_dotnet_path()?;
    let (file, parameters) = if helper.extension().and_then(|value| value.to_str()) == Some("dll") {
        (
            dotnet,
            format!("\"{}\" --install-service", helper.to_string_lossy()),
        )
    } else {
        (helper, "--install-service".to_owned())
    };
    let exit_code = run_elevated_and_wait(&file, &parameters, Duration::from_secs(120))?;
    if exit_code == 0 {
        Ok(())
    } else {
        Err(format!(
            "gamepad service installation failed (exit code {exit_code})"
        ))
    }
}

#[cfg(not(windows))]
fn install_service() -> Result<(), String> {
    Err("virtual gamepads require Windows".to_owned())
}

fn connect_on_demand_helper(shared: &Arc<Shared>) -> Result<Connection, String> {
    let helper = resolve_helper_path()?;
    let dotnet = resolve_dotnet_path()?;
    let pipe_name = format!("r2p-gamepad-{}-{}", std::process::id(), uuid_like());
    shared.update_status(|status| {
        status.error = None;
    });
    spawn_elevated(&dotnet, &helper, &pipe_name)?;

    let pipe_path = format!(r"\\.\pipe\{pipe_name}");
    let deadline = Instant::now() + Duration::from_secs(90);
    let file = loop {
        match OpenOptions::new().read(true).write(true).open(&pipe_path) {
            Ok(file) => break file,
            Err(err) => {
                if Instant::now() >= deadline {
                    return Err(format!(
                        "timed out waiting for the gamepad helper pipe: {err}"
                    ));
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
    };
    shared.connected.store(true, Ordering::Relaxed);
    shared.update_status(|status| {
        status.helper_running = true;
        status.service_mode = false;
    });
    Ok(Connection {
        writer: file,
        pending: Vec::new(),
        service_mode: false,
    })
}

fn handle_helper_line(line: &str, shared: &Shared) {
    let Ok(event) = serde_json::from_str::<HelperEvent>(line) else {
        tracing::warn!(event = "gamepad_helper_bad_line");
        return;
    };
    match event.event.as_str() {
        "hello" => {
            let mask = event.physical_mask.unwrap_or(0) & 0x0f;
            shared.update_status(|status| {
                status.physical_mask = mask;
                status.error = None;
            });
            shared.emit(GamepadEvent::Hello {
                physical_mask: mask,
            });
        }
        "slot_ready" => {
            if let Some(slot) = event.slot {
                shared.update_status(|status| {
                    if !status.controllers.contains(&slot) {
                        status.controllers.push(slot);
                        status.controllers.sort_unstable();
                    }
                });
                shared.emit(GamepadEvent::SlotReady { slot });
            }
        }
        "slot_removed" => {
            if let Some(slot) = event.slot {
                shared.update_status(|status| {
                    status.controllers.retain(|value| *value != slot);
                });
                shared.emit(GamepadEvent::SlotRemoved { slot });
            }
        }
        "rumble" => {
            if let Some(slot) = event.slot {
                shared.emit(GamepadEvent::Rumble {
                    slot,
                    left: event.left.unwrap_or(0.0).clamp(0.0, 1.0),
                    right: event.right.unwrap_or(0.0).clamp(0.0, 1.0),
                });
            }
        }
        "error" => {
            let message = event
                .message
                .unwrap_or_else(|| "gamepad helper error".to_owned());
            shared.update_status(|status| {
                status.error = Some(message.clone());
            });
            shared.emit(GamepadEvent::Error {
                slot: event.slot,
                message,
            });
        }
        "stopped" => {}
        _ => {}
    }
}

fn resolve_helper_path() -> Result<PathBuf, String> {
    if let Ok(path) = std::env::var("R2P_GAMEPAD_HELPER") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Ok(path);
        }
        return Err(format!(
            "R2P_GAMEPAD_HELPER does not point to a file: {}",
            path.display()
        ));
    }
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf));
    let mut candidates = Vec::new();
    if let Some(dir) = &exe_dir {
        candidates.push(dir.join("r2p-gamepad.dll"));
        candidates.push(dir.join("r2p-gamepad.exe"));
        candidates.push(dir.join("gamepad").join("r2p-gamepad.dll"));
        candidates.push(dir.join("gamepad").join("r2p-gamepad.exe"));
        if let Some(target_dir) = dir.parent() {
            candidates.push(target_dir.join("gamepad-helper").join("r2p-gamepad.dll"));
            candidates.push(target_dir.join("gamepad-helper").join("r2p-gamepad.exe"));
        }
    }
    for candidate in candidates {
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(
        "gamepad helper not found; run host/helper/r2p-gamepad/build.ps1 or set R2P_GAMEPAD_HELPER"
            .to_owned(),
    )
}

fn resolve_dotnet_path() -> Result<PathBuf, String> {
    if let Ok(path) = std::env::var("DOTNET_HOST_PATH")
        && Path::new(&path).is_file()
    {
        return Ok(PathBuf::from(path));
    }
    if let Ok(root) = std::env::var("DOTNET_ROOT") {
        let candidate = Path::new(&root).join("dotnet.exe");
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    if let Ok(program_files) = std::env::var("ProgramFiles") {
        let candidate = Path::new(&program_files).join("dotnet").join("dotnet.exe");
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    if let Ok(output) = ProcessCommand::new("where").arg("dotnet").output()
        && output.status.success()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        if let Some(first) = stdout.lines().map(str::trim).find(|line| !line.is_empty()) {
            let path = PathBuf::from(first);
            if path.is_file() {
                return Ok(path);
            }
        }
    }
    Err("dotnet.exe not found; install the .NET 10 runtime".to_owned())
}

#[cfg(windows)]
fn spawn_elevated(dotnet: &Path, helper: &Path, pipe_name: &str) -> Result<(), String> {
    if std::env::var("R2P_GAMEPAD_NO_ELEVATE").as_deref() == Ok("1") {
        let is_dll = helper.extension().and_then(|value| value.to_str()) == Some("dll");
        let mut command = if is_dll {
            let mut command = ProcessCommand::new(dotnet);
            command.arg(helper);
            command
        } else {
            ProcessCommand::new(helper)
        };
        command.args(["--pipe", pipe_name]);
        command
            .creation_flags(0x0800_0000)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|err| format!("failed to start gamepad helper: {err}"))?;
        return Ok(());
    }
    let (file, parameters) = if helper.extension().and_then(|value| value.to_str()) == Some("dll") {
        (
            dotnet.to_path_buf(),
            format!("\"{}\" --pipe {pipe_name}", helper.to_string_lossy()),
        )
    } else {
        (helper.to_path_buf(), format!("--pipe {pipe_name}"))
    };
    let verb = wide("runas");
    let file_wide = wide(&file.to_string_lossy());
    let params_wide = wide(&parameters);
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file_wide.as_ptr();
    info.lpParameters = params_wide.as_ptr();
    info.nShow = SW_HIDE;
    let ok = unsafe { ShellExecuteExW(&mut info) };
    if ok == 0 {
        let code = unsafe { GetLastError() };
        return Err(if code == 1223 {
            "gamepad helper elevation was cancelled".to_owned()
        } else {
            format!("failed to start gamepad helper elevated (Windows error {code})")
        });
    }
    if !info.hProcess.is_null() {
        let handle = info.hProcess;
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            let state = unsafe { WaitForSingleObject(handle, 0) };
            if state != WAIT_TIMEOUT {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        unsafe {
            CloseHandle(handle);
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn spawn_elevated(_dotnet: &Path, _helper: &Path, _pipe_name: &str) -> Result<(), String> {
    Err("virtual gamepads require Windows".to_owned())
}

#[cfg(windows)]
fn run_elevated_and_wait(
    file: &Path,
    parameters: &str,
    timeout: Duration,
) -> Result<u32, String> {
    let verb = wide("runas");
    let file_wide = wide(&file.to_string_lossy());
    let params_wide = wide(parameters);
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file_wide.as_ptr();
    info.lpParameters = params_wide.as_ptr();
    info.nShow = SW_HIDE;
    let ok = unsafe { ShellExecuteExW(&mut info) };
    if ok == 0 {
        let code = unsafe { GetLastError() };
        return Err(if code == 1223 {
            "administrator approval was cancelled".to_owned()
        } else {
            format!("failed to start elevated process (Windows error {code})")
        });
    }
    if info.hProcess.is_null() {
        return Err("elevated process handle unavailable".to_owned());
    }
    let handle = info.hProcess;
    let wait = unsafe { WaitForSingleObject(handle, timeout.as_millis() as u32) };
    if wait != 0 {
        unsafe {
            CloseHandle(handle);
        }
        return Err("timed out waiting for elevated process".to_owned());
    }
    let mut exit_code: u32 = 0;
    let ok = unsafe { GetExitCodeProcess(handle, &mut exit_code) };
    unsafe {
        CloseHandle(handle);
    }
    if ok == 0 {
        return Err(format!(
            "failed to read elevated process exit code (Windows error {})",
            unsafe { GetLastError() }
        ));
    }
    Ok(exit_code)
}

#[cfg(windows)]
fn wide(value: &str) -> Vec<u16> {
    std::ffi::OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn uuid_like() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0);
    nanos ^ (std::process::id() as u64).rotate_left(17)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_line_serializes_protocol_fields() {
        let line = serde_json::to_string(&StateLine {
            cmd: "state",
            slot: 2,
            buttons: 0x11,
            dpad: 0x08,
            lx: -0.5,
            ly: 0.25,
            rx: 0.0,
            ry: 0.0,
            lt: 1.0,
            rt: 0.0,
        })
        .expect("serialize");
        assert!(line.contains("\"cmd\":\"state\""));
        assert!(line.contains("\"slot\":2"));
        assert!(line.contains("\"buttons\":17"));
        assert!(line.contains("\"dpad\":8"));
    }

    #[test]
    fn helper_event_parser_reads_rumble_and_hello() {
        let hello: HelperEvent =
            serde_json::from_str(r#"{"event":"hello","physical_mask":5}"#).expect("hello");
        assert_eq!(hello.event, "hello");
        assert_eq!(hello.physical_mask, Some(5));
        let rumble: HelperEvent =
            serde_json::from_str(r#"{"event":"rumble","slot":3,"left":0.5,"right":1.0}"#)
                .expect("rumble");
        assert_eq!(rumble.slot, Some(3));
        assert_eq!(rumble.left, Some(0.5));
        assert_eq!(rumble.right, Some(1.0));
    }
}
