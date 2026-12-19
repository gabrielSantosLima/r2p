//! Windows media capture and encoding: WGC/DXGI-style desktop capture through
//! `windows-capture`, WASAPI loopback audio, and FFmpeg H.264 + Opus encoding.

pub mod annexb;
pub mod audio;
pub mod video;

/// Identifier for the Windows media backend.
pub const BACKEND: &str = "windows-wgc-wasapi-ffmpeg";

/// Returns whether this build targets Windows.
pub const fn is_windows() -> bool {
    cfg!(windows)
}

pub use audio::{AudioPacket, AudioPipeline};
pub use video::{CaptureBackend, VideoConfig, VideoFramePacket, VideoPipeline};
