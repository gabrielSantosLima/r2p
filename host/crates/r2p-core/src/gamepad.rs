//! Virtual gamepad input model shared by the host session and the Windows
//! HIDMaestro backend.

/// Maximum number of XInput virtual controllers supported by the host.
pub const MAX_GAMEPAD_SLOTS: u8 = 4;

/// Button bitmask shared with the Android client and the helper process.
pub mod buttons {
    pub const A: u32 = 1 << 0;
    pub const B: u32 = 1 << 1;
    pub const X: u32 = 1 << 2;
    pub const Y: u32 = 1 << 3;
    pub const LEFT_BUMPER: u32 = 1 << 4;
    pub const RIGHT_BUMPER: u32 = 1 << 5;
    pub const BACK: u32 = 1 << 6;
    pub const START: u32 = 1 << 7;
    pub const LEFT_STICK: u32 = 1 << 8;
    pub const RIGHT_STICK: u32 = 1 << 9;
    pub const GUIDE: u32 = 1 << 10;
    pub const ALL: u32 = GUIDE
        | RIGHT_STICK
        | LEFT_STICK
        | START
        | BACK
        | RIGHT_BUMPER
        | LEFT_BUMPER
        | Y
        | X
        | B
        | A;
}

/// D-pad bitmask shared with the Android client and the helper process.
pub mod dpad {
    pub const UP: u32 = 1 << 0;
    pub const DOWN: u32 = 1 << 1;
    pub const LEFT: u32 = 1 << 2;
    pub const RIGHT: u32 = 1 << 3;
    pub const ALL: u32 = UP | DOWN | LEFT | RIGHT;
}

/// One gamepad sample sent by a client.
///
/// Axes use the XInput-like normalized range `[-1, 1]` with `+X` right and
/// `+Y` down; triggers use `[0, 1]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GamepadState {
    pub buttons: u32,
    pub dpad: u32,
    pub left_x: f32,
    pub left_y: f32,
    pub right_x: f32,
    pub right_y: f32,
    pub left_trigger: f32,
    pub right_trigger: f32,
}

impl Default for GamepadState {
    fn default() -> Self {
        Self {
            buttons: 0,
            dpad: 0,
            left_x: 0.0,
            left_y: 0.0,
            right_x: 0.0,
            right_y: 0.0,
            left_trigger: 0.0,
            right_trigger: 0.0,
        }
    }
}

impl GamepadState {
    /// Clamps untrusted values into the protocol ranges.
    pub fn clamped(self) -> Self {
        let axis = |value: f32| {
            if value.is_finite() {
                value.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        };
        let trigger = |value: f32| {
            if value.is_finite() {
                value.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        Self {
            buttons: self.buttons & buttons::ALL,
            dpad: self.dpad & dpad::ALL,
            left_x: axis(self.left_x),
            left_y: axis(self.left_y),
            right_x: axis(self.right_x),
            right_y: axis(self.right_y),
            left_trigger: trigger(self.left_trigger),
            right_trigger: trigger(self.right_trigger),
        }
    }

    pub fn is_neutral(&self) -> bool {
        self.buttons == 0
            && self.dpad == 0
            && self.left_x == 0.0
            && self.left_y == 0.0
            && self.right_x == 0.0
            && self.right_y == 0.0
            && self.left_trigger == 0.0
            && self.right_trigger == 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_state_is_neutral() {
        assert!(GamepadState::default().is_neutral());
    }

    #[test]
    fn clamping_sanitizes_axes_triggers_and_masks() {
        let state = GamepadState {
            buttons: u32::MAX,
            dpad: u32::MAX,
            left_x: 3.0,
            left_y: f32::NAN,
            right_x: -3.0,
            right_y: f32::INFINITY,
            left_trigger: 2.0,
            right_trigger: -1.0,
        }
        .clamped();
        assert_eq!(state.buttons, buttons::ALL);
        assert_eq!(state.dpad, dpad::ALL);
        assert_eq!(state.left_x, 1.0);
        assert_eq!(state.left_y, 0.0);
        assert_eq!(state.right_x, -1.0);
        assert_eq!(state.right_y, 0.0);
        assert_eq!(state.left_trigger, 1.0);
        assert_eq!(state.right_trigger, 0.0);
    }
}
