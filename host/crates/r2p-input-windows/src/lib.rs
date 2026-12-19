//! Windows desktop input and virtual gamepad adapters.
//!
//! M1 keeps the backend boundary as a compiling placeholder. Desktop input
//! injection arrives in M3 and the HIDMaestro helper integration in M4.

/// Identifier for the placeholder backend.
pub const BACKEND: &str = "windows-input-placeholder";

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
