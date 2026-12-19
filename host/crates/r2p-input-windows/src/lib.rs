//! Windows desktop input injection using `SendInput`.

use r2p_core::session::HeldInput;
use thiserror::Error;

/// Identifier for the Windows SendInput backend.
pub const BACKEND: &str = "windows-sendinput";

#[derive(Debug, Error)]
pub enum InputError {
    #[error("SendInput failed: {0}")]
    SendInput(std::io::Error),
    #[error("unsupported mouse button {0}")]
    UnsupportedButton(u8),
}

/// Returns whether this build targets Windows.
pub const fn is_windows() -> bool {
    cfg!(windows)
}

#[cfg(windows)]
mod platform {
    use std::mem::size_of;

    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
        KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN,
        MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE,
        MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput,
    };

    use crate::InputError;

    fn send(input: INPUT) -> Result<(), InputError> {
        let sent = unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
        if sent == 0 {
            return Err(InputError::SendInput(std::io::Error::last_os_error()));
        }
        Ok(())
    }

    fn mouse_input(dx: i32, dy: i32, mouse_data: u32, flags: u32) -> INPUT {
        INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouseData: mouse_data,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn key_input(vk: u16, scan: u16, flags: u32) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: scan,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    pub fn mouse_move(dx: f32, dy: f32) -> Result<(), InputError> {
        let dx = dx.round() as i32;
        let dy = dy.round() as i32;
        if dx == 0 && dy == 0 {
            return Ok(());
        }
        send(mouse_input(dx, dy, 0, MOUSEEVENTF_MOVE))
    }

    pub fn mouse_button(button: u8, pressed: bool) -> Result<(), InputError> {
        let flag = match (button, pressed) {
            (1, true) => MOUSEEVENTF_LEFTDOWN,
            (1, false) => MOUSEEVENTF_LEFTUP,
            (2, true) => MOUSEEVENTF_RIGHTDOWN,
            (2, false) => MOUSEEVENTF_RIGHTUP,
            (3, true) => MOUSEEVENTF_MIDDLEDOWN,
            (3, false) => MOUSEEVENTF_MIDDLEUP,
            _ => return Err(InputError::UnsupportedButton(button)),
        };
        send(mouse_input(0, 0, 0, flag))
    }

    pub fn mouse_wheel(delta_x: f32, delta_y: f32) -> Result<(), InputError> {
        let vertical = (-delta_y * 120.0).round() as i32;
        if vertical != 0 {
            send(mouse_input(0, 0, vertical as u32, MOUSEEVENTF_WHEEL))?;
        }
        let horizontal = (delta_x * 120.0).round() as i32;
        if horizontal != 0 {
            send(mouse_input(0, 0, horizontal as u32, MOUSEEVENTF_HWHEEL))?;
        }
        Ok(())
    }

    pub fn key(code: &str, pressed: bool) -> Result<(), InputError> {
        let Some((vk, extended)) = crate::map_key(code) else {
            return Ok(());
        };
        let mut flags = 0u32;
        if extended {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if !pressed {
            flags |= KEYEVENTF_KEYUP;
        }
        send(key_input(vk, 0, flags))
    }

    pub fn text(value: &str) -> Result<(), InputError> {
        for unit in value.encode_utf16() {
            send(key_input(0, unit, KEYEVENTF_UNICODE))?;
            send(key_input(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP))?;
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod platform {
    use crate::InputError;

    pub fn mouse_move(_dx: f32, _dy: f32) -> Result<(), InputError> {
        Ok(())
    }
    pub fn mouse_button(_button: u8, _pressed: bool) -> Result<(), InputError> {
        Ok(())
    }
    pub fn mouse_wheel(_delta_x: f32, _delta_y: f32) -> Result<(), InputError> {
        Ok(())
    }
    pub fn key(_code: &str, _pressed: bool) -> Result<(), InputError> {
        Ok(())
    }
    pub fn text(_value: &str) -> Result<(), InputError> {
        Ok(())
    }
}

/// Injects relative mouse movement in screen pixels.
pub fn inject_mouse_move(dx: f32, dy: f32) -> Result<(), InputError> {
    platform::mouse_move(dx, dy)
}

/// Injects a mouse button press/release: 1 left, 2 right, 3 middle.
pub fn inject_mouse_button(button: u8, pressed: bool) -> Result<(), InputError> {
    platform::mouse_button(button, pressed)
}

/// Injects a horizontal/vertical mouse wheel delta.
pub fn inject_mouse_wheel(delta_x: f32, delta_y: f32) -> Result<(), InputError> {
    platform::mouse_wheel(delta_x, delta_y)
}

/// Injects a keyboard key press/release by DOM-style code.
pub fn inject_key(code: &str, pressed: bool) -> Result<(), InputError> {
    platform::key(code, pressed)
}

/// Types Unicode text through the keyboard input path.
pub fn inject_text(text: &str) -> Result<(), InputError> {
    platform::text(text)
}

/// Releases every input that was previously pressed for a client.
pub fn release_held_inputs(inputs: &[HeldInput]) {
    for input in inputs {
        match input {
            HeldInput::MouseButton(button) => {
                let _ = inject_mouse_button(*button, false);
            }
            HeldInput::Key(code) => {
                let _ = inject_key(code, false);
            }
        }
    }
}

/// Maps DOM-style key codes to a Windows virtual key and extended-key flag.
pub(crate) fn map_key(code: &str) -> Option<(u16, bool)> {
    let letter = code.strip_prefix("Key").filter(|rest| rest.len() == 1);
    if let Some(letter) = letter {
        let ch = letter.chars().next()?;
        if ch.is_ascii_alphabetic() {
            return Some((ch.to_ascii_uppercase() as u16, false));
        }
    }
    let digit = code.strip_prefix("Digit").filter(|rest| rest.len() == 1);
    if let Some(digit) = digit {
        let ch = digit.chars().next()?;
        if ch.is_ascii_digit() {
            return Some((ch as u16, false));
        }
    }
    if let Some(number) = code
        .strip_prefix('F')
        .and_then(|rest| rest.parse::<u16>().ok())
        && (1..=24).contains(&number)
    {
        return Some((0x70 + number - 1, false));
    }

    let mapped = match code {
        "Enter" => (0x0D, false),
        "Escape" => (0x1B, false),
        "Backspace" => (0x08, false),
        "Tab" => (0x09, false),
        "Space" => (0x20, false),
        "ArrowLeft" => (0x25, true),
        "ArrowUp" => (0x26, true),
        "ArrowRight" => (0x27, true),
        "ArrowDown" => (0x28, true),
        "Home" => (0x24, true),
        "End" => (0x23, true),
        "PageUp" => (0x21, true),
        "PageDown" => (0x22, true),
        "Insert" => (0x2D, true),
        "Delete" => (0x2E, true),
        "ControlLeft" | "ControlRight" | "Control" => (0x11, false),
        "ShiftLeft" | "ShiftRight" | "Shift" => (0x10, false),
        "AltLeft" | "AltRight" | "Alt" => (0x12, false),
        "MetaLeft" | "Meta" => (0x5B, true),
        "MetaRight" => (0x5C, true),
        "CapsLock" => (0x14, false),
        "Minus" => (0xBD, false),
        "Equal" => (0xBB, false),
        "BracketLeft" => (0xDB, false),
        "BracketRight" => (0xDD, false),
        "Backslash" => (0xDC, false),
        "Semicolon" => (0xBA, false),
        "Quote" => (0xDE, false),
        "Backquote" => (0xC0, false),
        "Comma" => (0xBC, false),
        "Period" => (0xBE, false),
        "Slash" => (0xBF, false),
        "VolumeMute" => (0xAD, true),
        "VolumeDown" => (0xAE, true),
        "VolumeUp" => (0xAF, true),
        "MediaPlayPause" => (0xB3, true),
        "MediaStop" => (0xB2, true),
        "MediaTrackNext" => (0xB0, true),
        "MediaTrackPrevious" => (0xB1, true),
        _ => return None,
    };
    Some(mapped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_is_named() {
        assert!(!BACKEND.is_empty());
    }

    #[test]
    fn maps_letters_digits_and_function_keys() {
        assert_eq!(map_key("KeyA"), Some((0x41, false)));
        assert_eq!(map_key("Digit7"), Some((0x37, false)));
        assert_eq!(map_key("F12"), Some((0x7B, false)));
        assert_eq!(map_key("F25"), None);
    }

    #[test]
    fn maps_special_and_media_keys() {
        assert_eq!(map_key("ArrowLeft"), Some((0x25, true)));
        assert_eq!(map_key("Enter"), Some((0x0D, false)));
        assert_eq!(map_key("VolumeUp"), Some((0xAF, true)));
        assert_eq!(map_key("MediaPlayPause"), Some((0xB3, true)));
        assert_eq!(map_key("Unknown"), None);
    }
}
