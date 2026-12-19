use std::io::{Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use windows_capture::capture::{Context, GraphicsCaptureApiHandler};
use windows_capture::frame::Frame;
use windows_capture::graphics_capture_api::InternalCaptureControl;
use windows_capture::monitor::Monitor;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
    MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
};

use crate::annexb::{AccessUnit, AnnexBUnits};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureBackend {
    /// Prefer native Windows Graphics Capture; fall back to FFmpeg gdigrab.
    Auto,
    /// Require native Windows Graphics Capture.
    NativeWgc,
    /// Use FFmpeg gdigrab capture.
    FfmpegGdigrab,
}

#[derive(Debug, Clone, Copy)]
pub struct VideoConfig {
    pub output_width: u32,
    pub output_height: u32,
    pub fps: u32,
    pub bitrate_bps: u32,
    pub backend: CaptureBackend,
}

impl Default for VideoConfig {
    fn default() -> Self {
        Self {
            output_width: 1920,
            output_height: 1080,
            fps: 60,
            bitrate_bps: 8_000_000,
            backend: CaptureBackend::Auto,
        }
    }
}

#[derive(Debug, Clone)]
pub struct VideoFramePacket {
    pub keyframe: bool,
    pub timestamp_us: u64,
    pub frame_id: u32,
    pub data: Vec<u8>,
}

pub struct VideoPipeline {
    stop: Arc<AtomicBool>,
    bitrate: Arc<AtomicU32>,
    restart: Arc<AtomicBool>,
    join: Mutex<Option<JoinHandle<()>>>,
}

impl VideoPipeline {
    pub fn start(
        config: VideoConfig,
        on_frame: impl Fn(VideoFramePacket) + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let encoder = detect_encoder(config.fps)?;
        let stop = Arc::new(AtomicBool::new(false));
        let bitrate = Arc::new(AtomicU32::new(config.bitrate_bps.max(500_000)));
        let restart = Arc::new(AtomicBool::new(false));
        let on_frame: Arc<dyn Fn(VideoFramePacket) + Send + Sync> = Arc::new(on_frame);

        let thread_stop = Arc::clone(&stop);
        let thread_bitrate = Arc::clone(&bitrate);
        let thread_restart = Arc::clone(&restart);
        let join = thread::Builder::new()
            .name("r2p-video".to_owned())
            .spawn(move || {
                run_video(
                    config,
                    encoder,
                    on_frame,
                    thread_stop,
                    thread_bitrate,
                    thread_restart,
                );
            })
            .map_err(|err| format!("failed to spawn video thread: {err}"))?;

        Ok(Self {
            stop,
            bitrate,
            restart,
            join: Mutex::new(Some(join)),
        })
    }

    /// Changes the target bitrate; the encoder restarts with a fresh keyframe.
    pub fn set_bitrate(&self, bitrate_bps: u32) {
        self.bitrate
            .store(bitrate_bps.max(500_000), Ordering::Relaxed);
        self.restart.store(true, Ordering::Relaxed);
    }

    /// Requests a fresh IDR by restarting the encoder.
    pub fn request_keyframe(&self) {
        self.restart.store(true, Ordering::Relaxed);
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        self.restart.store(false, Ordering::Relaxed);
        if let Ok(mut guard) = self.join.lock()
            && let Some(join) = guard.take()
        {
            let _ = join.join();
        }
    }
}

impl Drop for VideoPipeline {
    fn drop(&mut self) {
        self.stop();
    }
}

fn ffmpeg_command() -> Command {
    let mut command = Command::new("ffmpeg");
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

fn encoder_args(encoder: &str, fps: u32, bitrate: u32) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    match encoder {
        "h264_nvenc" => {
            args.extend(
                [
                    "-c:v",
                    "h264_nvenc",
                    "-preset",
                    "p1",
                    "-tune",
                    "ll",
                    "-zerolatency",
                    "1",
                    "-aud",
                    "1",
                ]
                .iter()
                .map(|value| (*value).to_owned()),
            );
        }
        "h264_mf" => {
            args.extend(["-c:v", "h264_mf"].iter().map(|value| (*value).to_owned()));
        }
        _ => {
            args.extend(
                [
                    "-c:v",
                    "libx264",
                    "-preset",
                    "ultrafast",
                    "-tune",
                    "zerolatency",
                ]
                .iter()
                .map(|value| (*value).to_owned()),
            );
        }
    }
    args.extend([
        "-g".to_owned(),
        fps.to_string(),
        "-bf".to_owned(),
        "0".to_owned(),
        "-b:v".to_owned(),
        bitrate.to_string(),
        "-maxrate".to_owned(),
        bitrate.to_string(),
        "-bufsize".to_owned(),
        (bitrate * 2).to_string(),
        "-pix_fmt".to_owned(),
        "yuv420p".to_owned(),
    ]);
    args
}

fn detect_encoder(fps: u32) -> Result<&'static str, String> {
    for encoder in ["h264_nvenc", "h264_mf", "libx264"] {
        let mut command = ffmpeg_command();
        command.args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=256x256:r=30",
            "-frames:v",
            "5",
        ]);
        command.args(encoder_args(encoder, fps, 1_000_000));
        command.args(["-f", "null", "-"]);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Ok(status) = command.status()
            && status.success()
        {
            return Ok(encoder);
        }
    }
    Err("no usable H.264 encoder found (tried h264_nvenc, h264_mf, libx264)".to_owned())
}

fn spawn_wgc_ffmpeg(
    monitor_width: u32,
    monitor_height: u32,
    config: &VideoConfig,
    bitrate: u32,
    encoder: &str,
) -> Result<(Child, ChildStdout, Option<ChildStdin>), String> {
    let mut command = ffmpeg_command();
    command.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "bgra",
        "-s",
        &format!("{monitor_width}x{monitor_height}"),
        "-r",
        &config.fps.to_string(),
        "-i",
        "pipe:0",
    ]);
    if monitor_width != config.output_width || monitor_height != config.output_height {
        command.args([
            "-vf",
            &format!(
                "scale={}:{}:flags=fast_bilinear",
                config.output_width, config.output_height
            ),
        ]);
    }
    command.args(encoder_args(encoder, config.fps, bitrate));
    command.args(["-f", "h264", "pipe:1"]);
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|err| format!("failed to spawn ffmpeg: {err}"))?;
    let stdout = child.stdout.take().ok_or("ffmpeg stdout missing")?;
    let stdin = child.stdin.take();
    Ok((child, stdout, stdin))
}

fn spawn_gdigrab_ffmpeg(
    config: &VideoConfig,
    bitrate: u32,
    encoder: &str,
) -> Result<(Child, ChildStdout, Option<ChildStdin>), String> {
    let mut command = ffmpeg_command();
    command.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "gdigrab",
        "-framerate",
        &config.fps.to_string(),
        "-i",
        "desktop",
        "-vf",
        &format!(
            "scale={}:{}:flags=fast_bilinear",
            config.output_width, config.output_height
        ),
    ]);
    command.args(encoder_args(encoder, config.fps, bitrate));
    command.args(["-f", "h264", "pipe:1"]);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|err| format!("failed to spawn ffmpeg: {err}"))?;
    let stdout = child.stdout.take().ok_or("ffmpeg stdout missing")?;
    Ok((child, stdout, None))
}

struct WgcFlags {
    stdin: Arc<Mutex<Option<ChildStdin>>>,
    stop: Arc<AtomicBool>,
    restart: Arc<AtomicBool>,
    started: mpsc::SyncSender<Result<(), String>>,
}

struct WgcCapture {
    stdin: Arc<Mutex<Option<ChildStdin>>>,
    stop: Arc<AtomicBool>,
    restart: Arc<AtomicBool>,
    scratch: Vec<u8>,
}

impl GraphicsCaptureApiHandler for WgcCapture {
    type Flags = WgcFlags;
    type Error = Box<dyn std::error::Error + Send + Sync>;

    fn new(ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
        let flags = ctx.flags;
        let _ = flags.started.send(Ok(()));
        Ok(Self {
            stdin: flags.stdin,
            stop: flags.stop,
            restart: flags.restart,
            scratch: Vec::new(),
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        capture_control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        if self.stop.load(Ordering::Relaxed) {
            capture_control.stop();
            return Ok(());
        }
        let buffer = frame.buffer()?;
        let data = buffer.as_nopadding_buffer(&mut self.scratch);
        let mut guard = self.stdin.lock().unwrap();
        if let Some(stdin) = guard.as_mut()
            && stdin.write_all(data).is_err()
        {
            self.restart.store(true, Ordering::Relaxed);
        }
        Ok(())
    }
}

fn start_wgc_capture(
    stdin: Arc<Mutex<Option<ChildStdin>>>,
    stop: Arc<AtomicBool>,
    restart: Arc<AtomicBool>,
) -> Result<JoinHandle<()>, String> {
    let (started_tx, started_rx) = mpsc::sync_channel(1);
    let thread_started = started_tx.clone();
    let handle = thread::Builder::new()
        .name("r2p-wgc".to_owned())
        .spawn(move || {
            let result = (|| -> Result<(), String> {
                let monitor = Monitor::primary().map_err(|err| err.to_string())?;
                let flags = WgcFlags {
                    stdin,
                    stop,
                    restart,
                    started: thread_started,
                };
                let settings = Settings::new(
                    monitor,
                    CursorCaptureSettings::WithCursor,
                    DrawBorderSettings::WithoutBorder,
                    SecondaryWindowSettings::Default,
                    MinimumUpdateIntervalSettings::Default,
                    DirtyRegionSettings::Default,
                    ColorFormat::Bgra8,
                    flags,
                );
                WgcCapture::start(settings).map_err(|err| err.to_string())
            })();
            if let Err(err) = result {
                let _ = started_tx.send(Err(err));
            }
        })
        .map_err(|err| format!("failed to spawn capture thread: {err}"))?;

    match started_rx.recv_timeout(Duration::from_secs(3)) {
        Ok(Ok(())) => Ok(handle),
        Ok(Err(err)) => {
            let _ = handle.join();
            Err(err)
        }
        Err(_) => Err("timed out starting Windows Graphics Capture".to_owned()),
    }
}

fn run_video(
    config: VideoConfig,
    encoder: &'static str,
    on_frame: Arc<dyn Fn(VideoFramePacket) + Send + Sync>,
    stop: Arc<AtomicBool>,
    bitrate: Arc<AtomicU32>,
    restart: Arc<AtomicBool>,
) {
    let monitor_size = Monitor::primary()
        .ok()
        .and_then(|monitor| monitor.width().ok().zip(monitor.height().ok()))
        .filter(|(width, height)| *width > 0 && *height > 0);

    let mut use_wgc = config.backend != CaptureBackend::FfmpegGdigrab && monitor_size.is_some();
    if config.backend == CaptureBackend::NativeWgc && monitor_size.is_none() {
        tracing::error!(
            event = "video_capture_error",
            "failed to query primary monitor"
        );
        return;
    }

    let stdin_slot: Arc<Mutex<Option<ChildStdin>>> = Arc::new(Mutex::new(None));
    let mut capture_thread: Option<JoinHandle<()>> = None;
    let mut capture_started = false;

    while !stop.load(Ordering::Relaxed) {
        let current_bitrate = bitrate.load(Ordering::Relaxed);
        let spawn_result = if use_wgc {
            let (monitor_width, monitor_height) = monitor_size.unwrap_or((1920, 1080));
            spawn_wgc_ffmpeg(
                monitor_width,
                monitor_height,
                &config,
                current_bitrate,
                encoder,
            )
        } else {
            spawn_gdigrab_ffmpeg(&config, current_bitrate, encoder)
        };
        let (mut child, stdout, stdin) = match spawn_result {
            Ok(result) => result,
            Err(err) => {
                tracing::error!(event = "video_spawn_error", error = %err);
                break;
            }
        };
        *stdin_slot.lock().unwrap() = stdin;

        if use_wgc && !capture_started {
            match start_wgc_capture(
                Arc::clone(&stdin_slot),
                Arc::clone(&stop),
                Arc::clone(&restart),
            ) {
                Ok(handle) => {
                    capture_thread = Some(handle);
                    capture_started = true;
                    let (width, height) = monitor_size.unwrap_or((0, 0));
                    tracing::info!(
                        event = "video_capture_started",
                        backend = "wgc",
                        encoder,
                        width,
                        height,
                        bitrate = current_bitrate
                    );
                }
                Err(err) => {
                    tracing::warn!(
                        event = "wgc_start_failed",
                        error = %err,
                        "falling back to ffmpeg gdigrab capture"
                    );
                    use_wgc = false;
                    let _ = child.kill();
                    let _ = child.wait();
                    *stdin_slot.lock().unwrap() = None;
                    continue;
                }
            }
        } else if !use_wgc && capture_thread.is_none() {
            tracing::info!(
                event = "video_capture_started",
                backend = "gdigrab",
                encoder,
                bitrate = current_bitrate
            );
        }

        let reader_stop = Arc::clone(&stop);
        let reader_frames = Arc::clone(&on_frame);
        let reader = thread::spawn(move || {
            read_ffmpeg_stdout(stdout, reader_frames, reader_stop);
        });

        loop {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            if restart.swap(false, Ordering::Relaxed) {
                tracing::info!(
                    event = "video_encoder_restart",
                    bitrate = bitrate.load(Ordering::Relaxed)
                );
                break;
            }
            match child.try_wait() {
                Ok(Some(status)) => {
                    tracing::warn!(event = "video_ffmpeg_exit", ?status);
                    break;
                }
                Ok(None) => {}
                Err(err) => {
                    tracing::warn!(event = "video_wait_error", error = %err);
                    break;
                }
            }
            thread::sleep(Duration::from_millis(10));
        }

        let _ = child.kill();
        let _ = child.wait();
        *stdin_slot.lock().unwrap() = None;
        let _ = reader.join();

        if use_wgc && capture_thread.as_ref().is_some_and(JoinHandle::is_finished) {
            capture_thread = None;
            capture_started = false;
            if stop.load(Ordering::Relaxed) {
                break;
            }
            tracing::warn!(event = "video_capture_ended", "restarting capture");
        }
        if stop.load(Ordering::Relaxed) {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }

    stop.store(true, Ordering::Relaxed);
    *stdin_slot.lock().unwrap() = None;
    if let Some(handle) = capture_thread {
        let _ = handle.join();
    }
}

fn read_ffmpeg_stdout(
    stdout: ChildStdout,
    on_frame: Arc<dyn Fn(VideoFramePacket) + Send + Sync>,
    stop: Arc<AtomicBool>,
) {
    let mut reader = std::io::BufReader::new(stdout);
    let mut units = AnnexBUnits::new();
    let mut frame_id = 0u32;
    let mut chunk = [0u8; 64 * 1024];
    let mut emit = |unit: AccessUnit| {
        let packet = VideoFramePacket {
            keyframe: unit.keyframe,
            timestamp_us: epoch_us(),
            frame_id,
            data: unit.data,
        };
        frame_id = frame_id.wrapping_add(1);
        on_frame(packet);
    };

    loop {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => units.push(&chunk[..count], &mut emit),
            Err(_) => break,
        }
    }
    units.flush(&mut emit);
}

fn epoch_us() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_micros() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoder_args_include_rate_and_keyframe_interval() {
        let args = encoder_args("h264_nvenc", 60, 8_000_000);
        assert!(args.windows(2).any(|pair| pair == ["-c:v", "h264_nvenc"]));
        assert!(args.windows(2).any(|pair| pair == ["-g", "60"]));
        assert!(args.windows(2).any(|pair| pair == ["-b:v", "8000000"]));
        let fallback = encoder_args("libx264", 30, 2_000_000);
        assert!(fallback.windows(2).any(|pair| pair == ["-c:v", "libx264"]));
    }

    #[test]
    #[ignore]
    fn video_pipeline_smoke() {
        let frames = Arc::new(Mutex::new(Vec::<(bool, usize)>::new()));
        let captured = Arc::clone(&frames);
        let pipeline = VideoPipeline::start(VideoConfig::default(), move |frame| {
            captured
                .lock()
                .unwrap()
                .push((frame.keyframe, frame.data.len()));
        })
        .expect("start video pipeline");
        thread::sleep(Duration::from_secs(3));
        pipeline.stop();
        let frames = frames.lock().unwrap();
        let count = frames.len();
        let keyframes = frames.iter().filter(|(key, _)| *key).count();
        let bytes: usize = frames.iter().map(|(_, len)| *len).sum();
        println!(
            "VIDEO_SMOKE frames={count} keyframes={keyframes} bytes={bytes} fps={:.2}",
            count as f64 / 3.0
        );
        assert!(count > 20, "expected captured frames");
    }

    #[test]
    #[ignore]
    fn video_pipeline_smoke_native_1440() {
        let frames = Arc::new(Mutex::new(Vec::<(bool, usize)>::new()));
        let captured = Arc::clone(&frames);
        let pipeline = VideoPipeline::start(
            VideoConfig {
                output_width: 2560,
                output_height: 1440,
                ..Default::default()
            },
            move |frame| {
                captured
                    .lock()
                    .unwrap()
                    .push((frame.keyframe, frame.data.len()));
            },
        )
        .expect("start video pipeline");
        thread::sleep(Duration::from_secs(3));
        pipeline.stop();
        let frames = frames.lock().unwrap();
        let count = frames.len();
        let bytes: usize = frames.iter().map(|(_, len)| *len).sum();
        println!(
            "VIDEO_SMOKE_NATIVE_1440 frames={count} bytes={bytes} fps={:.2}",
            count as f64 / 3.0
        );
    }

    #[test]
    #[ignore]
    fn video_pipeline_smoke_gdigrab() {
        let frames = Arc::new(Mutex::new(Vec::<(bool, usize)>::new()));
        let captured = Arc::clone(&frames);
        let pipeline = VideoPipeline::start(
            VideoConfig {
                backend: CaptureBackend::FfmpegGdigrab,
                ..Default::default()
            },
            move |frame| {
                captured
                    .lock()
                    .unwrap()
                    .push((frame.keyframe, frame.data.len()));
            },
        )
        .expect("start video pipeline");
        thread::sleep(Duration::from_secs(3));
        pipeline.stop();
        let frames = frames.lock().unwrap();
        let count = frames.len();
        let bytes: usize = frames.iter().map(|(_, len)| *len).sum();
        println!(
            "VIDEO_SMOKE_GDIGRAB frames={count} bytes={bytes} fps={:.2}",
            count as f64 / 3.0
        );
        assert!(count > 20, "expected captured frames");
    }
}
