//! Windows capture, encoding and streaming adapters.
//!
//! M1 keeps the backend boundary as a compiling placeholder. Native Windows
//! Graphics Capture, WASAPI loopback and H.264/Opus streaming arrive in M3.

/// Identifier for the placeholder backend.
pub const BACKEND: &str = "windows-media-placeholder";

/// Returns whether this build targets Windows.
pub const fn is_windows() -> bool {
    cfg!(windows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_is_named() {
        assert!(!BACKEND.is_empty());
    }
}
