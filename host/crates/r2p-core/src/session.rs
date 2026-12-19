use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

use crate::gamepad::MAX_GAMEPAD_SLOTS;
use crate::trust::Permissions;

/// Permission dimension toggled from the host UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionKind {
    Mouse,
    Keyboard,
    Gamepad,
}

/// Active input surface of a client. Mouse and keyboard are blocked while the
/// client is in gamepad mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InputMode {
    #[default]
    Desktop,
    Gamepad,
}

/// An input currently held down by a client.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum HeldInput {
    MouseButton(u8),
    Key(String),
}

/// Held inputs tracked per client so disconnects and revocations can release them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeldInputs {
    mouse_buttons: BTreeSet<u8>,
    keys: BTreeSet<String>,
}

impl HeldInputs {
    pub fn is_empty(&self) -> bool {
        self.mouse_buttons.is_empty() && self.keys.is_empty()
    }

    pub fn len(&self) -> usize {
        self.mouse_buttons.len() + self.keys.len()
    }

    pub fn insert(&mut self, input: HeldInput) {
        match input {
            HeldInput::MouseButton(button) => {
                self.mouse_buttons.insert(button);
            }
            HeldInput::Key(code) => {
                self.keys.insert(code);
            }
        }
    }

    pub fn contains(&self, input: &HeldInput) -> bool {
        match input {
            HeldInput::MouseButton(button) => self.mouse_buttons.contains(button),
            HeldInput::Key(code) => self.keys.contains(code),
        }
    }

    pub fn remove(&mut self, input: &HeldInput) {
        match input {
            HeldInput::MouseButton(button) => {
                self.mouse_buttons.remove(button);
            }
            HeldInput::Key(code) => {
                self.keys.remove(code);
            }
        }
    }

    pub fn drain_all(&mut self) -> Vec<HeldInput> {
        let mut released = Vec::with_capacity(self.len());
        released.extend(
            self.mouse_buttons
                .iter()
                .copied()
                .map(HeldInput::MouseButton),
        );
        released.extend(self.keys.iter().cloned().map(HeldInput::Key));
        self.mouse_buttons.clear();
        self.keys.clear();
        released
    }
}

/// Live session state for one connected client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientSession {
    pub client_id: String,
    pub device_id: String,
    pub display_name: String,
    pub platform: String,
    pub address: String,
    pub permissions: Permissions,
    pub muted: bool,
    pub connected_at_ms: u64,
    pub last_seen_ms: u64,
    pub held_inputs: HeldInputs,
    pub input_mode: InputMode,
}

/// Inputs released for one client as a side effect of a state change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleasedInputs {
    pub client_id: String,
    pub inputs: Vec<HeldInput>,
}

/// Result of changing a client permission.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PermissionUpdate {
    pub changed: bool,
    pub released: Vec<ReleasedInputs>,
    pub ownership_revoked_from: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SessionError {
    #[error("client not found: {0}")]
    ClientNotFound(String),
    #[error("invalid gamepad slot: {0}")]
    InvalidGamepadSlot(u8),
    #[error("gamepad slot is reserved by a physical controller: {0}")]
    GamepadSlotReserved(u8),
    #[error("client has no gamepad permission: {0}")]
    GamepadPermissionRequired(String),
}

/// In-memory multi-client session registry with permission and input-release rules.
#[derive(Debug, Clone, Default)]
pub struct SessionRegistry {
    clients: BTreeMap<String, ClientSession>,
    inputs_paused: bool,
    reserved_gamepad_slots: u8,
}

impl SessionRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn inputs_paused(&self) -> bool {
        self.inputs_paused
    }

    pub fn is_empty(&self) -> bool {
        self.clients.is_empty()
    }

    pub fn len(&self) -> usize {
        self.clients.len()
    }

    pub fn clients(&self) -> impl Iterator<Item = &ClientSession> {
        self.clients.values()
    }

    pub fn get(&self, client_id: &str) -> Option<&ClientSession> {
        self.clients.get(client_id)
    }

    pub fn add_client(&mut self, mut session: ClientSession) {
        session.input_mode = InputMode::Desktop;
        if !session.permissions.gamepad
            || !self.slot_available(session.permissions.gamepad_slot, Some(&session.client_id))
        {
            session.permissions.gamepad_slot = 0;
        }
        self.clients.insert(session.client_id.clone(), session);
        self.auto_assign_gamepad_slots();
    }

    /// Removes a client and returns any inputs that must be released.
    pub fn remove_client(&mut self, client_id: &str) -> Option<(ClientSession, Vec<HeldInput>)> {
        let mut session = self.clients.remove(client_id)?;
        let released = session.held_inputs.drain_all();
        self.auto_assign_gamepad_slots();
        Some((session, released))
    }

    fn slot_reserved(&self, slot: u8) -> bool {
        (1..=MAX_GAMEPAD_SLOTS).contains(&slot)
            && self.reserved_gamepad_slots & (1 << (slot - 1)) != 0
    }

    fn slot_used_by_other(&self, slot: u8, client_id: &str) -> bool {
        self.clients
            .iter()
            .any(|(id, client)| id != client_id && client.permissions.gamepad_slot == slot)
    }

    fn slot_available(&self, slot: u8, client_id: Option<&str>) -> bool {
        if !(1..=MAX_GAMEPAD_SLOTS).contains(&slot) || self.slot_reserved(slot) {
            return false;
        }
        match client_id {
            Some(client_id) => !self.slot_used_by_other(slot, client_id),
            None => !self
                .clients
                .values()
                .any(|client| client.permissions.gamepad_slot == slot),
        }
    }

    /// Marks XInput slots occupied by physical host controllers as reserved.
    pub fn set_reserved_gamepad_slots(&mut self, mask: u8) {
        let mask = mask & ((1 << MAX_GAMEPAD_SLOTS) - 1);
        self.reserved_gamepad_slots = mask;
        for client in self.clients.values_mut() {
            let slot = client.permissions.gamepad_slot;
            if client.permissions.gamepad
                && (1..=MAX_GAMEPAD_SLOTS).contains(&slot)
                && mask & (1 << (slot - 1)) != 0
            {
                client.permissions.gamepad_slot = 0;
            }
        }
        self.auto_assign_gamepad_slots();
    }

    pub fn reserved_gamepad_slots(&self) -> u8 {
        self.reserved_gamepad_slots
    }

    /// Assigns free slots to waiting clients with gamepad permission.
    /// Returns the clients whose slot changed.
    pub fn auto_assign_gamepad_slots(&mut self) -> Vec<(String, u8)> {
        let mut changed = Vec::new();
        for slot in 1..=MAX_GAMEPAD_SLOTS {
            if self.slot_reserved(slot)
                || self
                    .clients
                    .values()
                    .any(|client| client.permissions.gamepad_slot == slot)
            {
                continue;
            }
            let waiting = self
                .clients
                .iter()
                .find(|(_, client)| {
                    client.permissions.gamepad && client.permissions.gamepad_slot == 0
                })
                .map(|(id, _)| id.clone());
            if let Some(client_id) = waiting
                && let Some(client) = self.clients.get_mut(&client_id)
            {
                client.permissions.gamepad_slot = slot;
                changed.push((client_id, slot));
            }
        }
        changed
    }

    /// Manually reassigns a client's gamepad slot, swapping with any occupant.
    pub fn set_gamepad_slot(&mut self, client_id: &str, slot: u8) -> Result<(), SessionError> {
        if !(1..=MAX_GAMEPAD_SLOTS).contains(&slot) {
            return Err(SessionError::InvalidGamepadSlot(slot));
        }
        if self.slot_reserved(slot) {
            return Err(SessionError::GamepadSlotReserved(slot));
        }
        let Some(current) = self.clients.get(client_id) else {
            return Err(SessionError::ClientNotFound(client_id.to_owned()));
        };
        if !current.permissions.gamepad {
            return Err(SessionError::GamepadPermissionRequired(
                client_id.to_owned(),
            ));
        }
        let previous = current.permissions.gamepad_slot;
        if previous == slot {
            return Ok(());
        }
        let occupant = self
            .clients
            .iter()
            .find(|(id, client)| {
                id.as_str() != client_id && client.permissions.gamepad_slot == slot
            })
            .map(|(id, _)| id.clone());
        if let Some(occupant_id) = occupant
            && let Some(occupant) = self.clients.get_mut(&occupant_id)
        {
            occupant.permissions.gamepad_slot = previous;
        }
        if let Some(client) = self.clients.get_mut(client_id) {
            client.permissions.gamepad_slot = slot;
        }
        Ok(())
    }

    /// Returns the client currently owning a gamepad slot.
    pub fn gamepad_slot_owner(&self, slot: u8) -> Option<&ClientSession> {
        self.clients
            .values()
            .find(|client| client.permissions.gamepad_slot == slot)
    }

    /// Switches the client input surface; entering gamepad mode releases mouse
    /// and keyboard inputs held by the client.
    pub fn set_input_mode(
        &mut self,
        client_id: &str,
        mode: InputMode,
    ) -> Result<Vec<HeldInput>, SessionError> {
        let client = self
            .clients
            .get_mut(client_id)
            .ok_or_else(|| SessionError::ClientNotFound(client_id.to_owned()))?;
        client.input_mode = mode;
        if mode == InputMode::Gamepad {
            Ok(client.held_inputs.drain_all())
        } else {
            Ok(Vec::new())
        }
    }

    pub fn heartbeat(&mut self, client_id: &str, now_ms: u64) -> Result<(), SessionError> {
        let client = self
            .clients
            .get_mut(client_id)
            .ok_or_else(|| SessionError::ClientNotFound(client_id.to_owned()))?;
        client.last_seen_ms = now_ms;
        Ok(())
    }

    pub fn stale_clients(&self, now_ms: u64, timeout_ms: u64) -> Vec<String> {
        self.clients
            .values()
            .filter(|client| now_ms.saturating_sub(client.last_seen_ms) > timeout_ms)
            .map(|client| client.client_id.clone())
            .collect()
    }

    /// Grants or revokes one permission. Mouse/keyboard have a single owner:
    /// granting either to a client revokes both from every other client.
    pub fn set_permission(
        &mut self,
        client_id: &str,
        kind: PermissionKind,
        allowed: bool,
    ) -> Result<PermissionUpdate, SessionError> {
        if !self.clients.contains_key(client_id) {
            return Err(SessionError::ClientNotFound(client_id.to_owned()));
        }

        let mut update = PermissionUpdate::default();

        if allowed && matches!(kind, PermissionKind::Mouse | PermissionKind::Keyboard) {
            for (other_id, other) in self.clients.iter_mut() {
                if other_id == client_id {
                    continue;
                }
                if other.permissions.mouse || other.permissions.keyboard {
                    other.permissions.mouse = false;
                    other.permissions.keyboard = false;
                    update.ownership_revoked_from.push(other_id.clone());
                    let released = other.held_inputs.drain_all();
                    if !released.is_empty() {
                        update.released.push(ReleasedInputs {
                            client_id: other_id.clone(),
                            inputs: released,
                        });
                    }
                }
            }
        }

        let before = self
            .clients
            .get(client_id)
            .expect("client existence checked above")
            .permissions;
        {
            let client = self
                .clients
                .get_mut(client_id)
                .expect("client existence checked above");
            match kind {
                PermissionKind::Mouse => client.permissions.mouse = allowed,
                PermissionKind::Keyboard => client.permissions.keyboard = allowed,
                PermissionKind::Gamepad => {
                    client.permissions.gamepad = allowed;
                    if !allowed {
                        client.permissions.gamepad_slot = 0;
                    }
                }
            }
            if !allowed && before != client.permissions {
                let released = client.held_inputs.drain_all();
                if !released.is_empty() {
                    update.released.push(ReleasedInputs {
                        client_id: client_id.to_owned(),
                        inputs: released,
                    });
                }
            }
        }
        if kind == PermissionKind::Gamepad {
            self.auto_assign_gamepad_slots();
        }
        let after = self
            .clients
            .get(client_id)
            .expect("client existence checked above")
            .permissions;
        update.changed = before != after;

        Ok(update)
    }

    /// Mutes or unmutes a client. Muting releases any held inputs.
    pub fn set_muted(
        &mut self,
        client_id: &str,
        muted: bool,
    ) -> Result<Vec<HeldInput>, SessionError> {
        let client = self
            .clients
            .get_mut(client_id)
            .ok_or_else(|| SessionError::ClientNotFound(client_id.to_owned()))?;
        client.muted = muted;
        if muted {
            Ok(client.held_inputs.drain_all())
        } else {
            Ok(Vec::new())
        }
    }

    /// Pauses or resumes all remote inputs, releasing every held input on pause.
    pub fn set_inputs_paused(&mut self, paused: bool) -> Vec<ReleasedInputs> {
        self.inputs_paused = paused;
        if paused {
            self.release_all()
        } else {
            Vec::new()
        }
    }

    pub fn release_all(&mut self) -> Vec<ReleasedInputs> {
        let mut released = Vec::new();
        for (client_id, client) in self.clients.iter_mut() {
            let inputs = client.held_inputs.drain_all();
            if !inputs.is_empty() {
                released.push(ReleasedInputs {
                    client_id: client_id.clone(),
                    inputs,
                });
            }
        }
        released
    }

    /// Releases all inputs held by one client (for example on disconnect).
    pub fn release_inputs(&mut self, client_id: &str) -> Result<Vec<HeldInput>, SessionError> {
        let client = self
            .clients
            .get_mut(client_id)
            .ok_or_else(|| SessionError::ClientNotFound(client_id.to_owned()))?;
        Ok(client.held_inputs.drain_all())
    }

    /// Returns whether a client may currently send mouse movement or buttons.
    pub fn allows_mouse(&self, client_id: &str) -> bool {
        !self.inputs_paused
            && self.clients.get(client_id).is_some_and(|client| {
                !client.muted && client.permissions.mouse && client.input_mode == InputMode::Desktop
            })
    }

    /// Returns whether a client may currently send keyboard events or text.
    pub fn allows_keyboard(&self, client_id: &str) -> bool {
        !self.inputs_paused
            && self.clients.get(client_id).is_some_and(|client| {
                !client.muted
                    && client.permissions.keyboard
                    && client.input_mode == InputMode::Desktop
            })
    }

    /// Returns whether a client may currently drive its virtual gamepad.
    pub fn allows_gamepad(&self, client_id: &str) -> bool {
        !self.inputs_paused
            && self.clients.get(client_id).is_some_and(|client| {
                !client.muted
                    && client.permissions.gamepad
                    && (1..=MAX_GAMEPAD_SLOTS).contains(&client.permissions.gamepad_slot)
                    && !self.slot_reserved(client.permissions.gamepad_slot)
            })
    }

    /// Returns the slot assigned to a client allowed to use its gamepad.
    pub fn active_gamepad_slot(&self, client_id: &str) -> Option<u8> {
        if !self.allows_gamepad(client_id) {
            return None;
        }
        self.clients
            .get(client_id)
            .map(|client| client.permissions.gamepad_slot)
    }

    /// Returns the slot for an accepted gamepad input sample. Clients must be
    /// in gamepad mode and have an active permission and slot.
    pub fn gamepad_input_slot(&self, client_id: &str) -> Option<u8> {
        if !self.allows_gamepad(client_id) {
            return None;
        }
        self.clients.get(client_id).and_then(|client| {
            (client.input_mode == InputMode::Gamepad).then_some(client.permissions.gamepad_slot)
        })
    }

    /// Records a pressed input when the client is currently allowed to send it.
    pub fn record_held_input(
        &mut self,
        client_id: &str,
        input: HeldInput,
    ) -> Result<bool, SessionError> {
        if self.inputs_paused {
            return Ok(false);
        }
        let client = self
            .clients
            .get_mut(client_id)
            .ok_or_else(|| SessionError::ClientNotFound(client_id.to_owned()))?;
        if client.muted || client.input_mode != InputMode::Desktop {
            return Ok(false);
        }
        let allowed = match &input {
            HeldInput::MouseButton(_) => client.permissions.mouse,
            HeldInput::Key(_) => client.permissions.keyboard,
        };
        if !allowed {
            return Ok(false);
        }
        client.held_inputs.insert(input);
        Ok(true)
    }

    /// Records a released input, returning whether it was held by this client.
    pub fn release_held_input(
        &mut self,
        client_id: &str,
        input: &HeldInput,
    ) -> Result<bool, SessionError> {
        let client = self
            .clients
            .get_mut(client_id)
            .ok_or_else(|| SessionError::ClientNotFound(client_id.to_owned()))?;
        let contained = client.held_inputs.contains(input);
        client.held_inputs.remove(input);
        Ok(contained)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(client_id: &str, device_id: &str, now_ms: u64) -> ClientSession {
        ClientSession {
            client_id: client_id.to_owned(),
            device_id: device_id.to_owned(),
            display_name: "Phone".to_owned(),
            platform: "android".to_owned(),
            address: "192.168.1.10:5000".to_owned(),
            permissions: Permissions::default(),
            muted: false,
            connected_at_ms: now_ms,
            last_seen_ms: now_ms,
            held_inputs: HeldInputs::default(),
            input_mode: InputMode::Desktop,
        }
    }

    #[test]
    fn default_permissions_deny_inputs() {
        let mut registry = SessionRegistry::new();
        registry.add_client(session("c1", "d1", 100));
        assert!(!registry.get("c1").expect("client").permissions.any_input());
        assert!(
            !registry
                .record_held_input("c1", HeldInput::Key("KeyA".into()))
                .expect("record")
        );
    }

    #[test]
    fn mouse_and_keyboard_have_a_single_owner() {
        let mut registry = SessionRegistry::new();
        registry.add_client(session("c1", "d1", 100));
        registry.add_client(session("c2", "d2", 100));

        registry
            .set_permission("c1", PermissionKind::Mouse, true)
            .expect("grant");
        registry
            .set_permission("c1", PermissionKind::Keyboard, true)
            .expect("grant");
        assert!(registry.get("c1").expect("c1").permissions.mouse);
        assert!(registry.get("c1").expect("c1").permissions.keyboard);

        let update = registry
            .set_permission("c2", PermissionKind::Mouse, true)
            .expect("grant");
        assert_eq!(update.ownership_revoked_from, vec!["c1".to_owned()]);
        let c1 = registry.get("c1").expect("c1");
        let c2 = registry.get("c2").expect("c2");
        assert!(!c1.permissions.mouse);
        assert!(!c1.permissions.keyboard);
        assert!(c2.permissions.mouse);
        assert!(!c2.permissions.keyboard);
    }

    #[test]
    fn revoking_permission_releases_held_inputs() {
        let mut registry = SessionRegistry::new();
        registry.add_client(session("c1", "d1", 100));
        registry
            .set_permission("c1", PermissionKind::Keyboard, true)
            .expect("grant");
        registry
            .set_permission("c1", PermissionKind::Mouse, true)
            .expect("grant");
        assert!(
            registry
                .record_held_input("c1", HeldInput::Key("KeyA".into()))
                .expect("record")
        );
        assert!(
            registry
                .record_held_input("c1", HeldInput::MouseButton(1))
                .expect("record")
        );

        let update = registry
            .set_permission("c1", PermissionKind::Mouse, false)
            .expect("revoke");

        assert!(update.changed);
        assert_eq!(update.released.len(), 1);
        assert_eq!(update.released[0].inputs.len(), 2);
        assert!(registry.get("c1").expect("c1").held_inputs.is_empty());
    }

    #[test]
    fn taking_over_mouse_releases_previous_owner_inputs() {
        let mut registry = SessionRegistry::new();
        registry.add_client(session("c1", "d1", 100));
        registry.add_client(session("c2", "d2", 100));
        registry
            .set_permission("c1", PermissionKind::Mouse, true)
            .expect("grant");
        registry
            .record_held_input("c1", HeldInput::MouseButton(2))
            .expect("record");

        let update = registry
            .set_permission("c2", PermissionKind::Mouse, true)
            .expect("grant");

        assert_eq!(update.ownership_revoked_from, vec!["c1".to_owned()]);
        assert_eq!(update.released.len(), 1);
        assert_eq!(update.released[0].client_id, "c1");
        assert!(registry.get("c1").expect("c1").held_inputs.is_empty());
    }

    #[test]
    fn mute_releases_held_inputs_and_blocks_new_ones() {
        let mut registry = SessionRegistry::new();
        registry.add_client(session("c1", "d1", 100));
        registry
            .set_permission("c1", PermissionKind::Keyboard, true)
            .expect("grant");
        registry
            .record_held_input("c1", HeldInput::Key("KeyB".into()))
            .expect("record");

        let released = registry.set_muted("c1", true).expect("mute");

        assert_eq!(released, vec![HeldInput::Key("KeyB".into())]);
        assert!(
            !registry
                .record_held_input("c1", HeldInput::Key("KeyC".into()))
                .expect("record")
        );
    }

    #[test]
    fn pausing_inputs_releases_every_client() {
        let mut registry = SessionRegistry::new();
        registry.add_client(session("c1", "d1", 100));
        registry.add_client(session("c2", "d2", 100));
        for client in ["c1", "c2"] {
            registry
                .set_permission(client, PermissionKind::Keyboard, true)
                .expect("grant");
        }
        // c2 owns keyboard after the grant above.
        registry
            .record_held_input("c2", HeldInput::Key("KeyX".into()))
            .expect("record");

        let released = registry.set_inputs_paused(true);

        assert_eq!(released.len(), 1);
        assert_eq!(released[0].client_id, "c2");
        assert!(registry.inputs_paused());
        assert!(
            !registry
                .record_held_input("c2", HeldInput::Key("KeyY".into()))
                .expect("record")
        );
    }

    #[test]
    fn disconnect_releases_held_inputs() {
        let mut registry = SessionRegistry::new();
        registry.add_client(session("c1", "d1", 100));
        registry
            .set_permission("c1", PermissionKind::Keyboard, true)
            .expect("grant");
        registry
            .record_held_input("c1", HeldInput::Key("KeyZ".into()))
            .expect("record");

        let (removed, released) = registry.remove_client("c1").expect("remove");

        assert_eq!(removed.client_id, "c1");
        assert_eq!(released, vec![HeldInput::Key("KeyZ".into())]);
        assert!(registry.get("c1").is_none());
    }

    #[test]
    fn stale_clients_are_detected_from_heartbeats() {
        let mut registry = SessionRegistry::new();
        registry.add_client(session("c1", "d1", 100));
        registry.add_client(session("c2", "d2", 100));

        registry.heartbeat("c1", 3_000).expect("heartbeat");

        let stale = registry.stale_clients(5_500, 3_000);
        assert_eq!(stale, vec!["c2".to_owned()]);
    }

    #[test]
    fn gamepad_permission_can_be_granted_and_revoked() {
        let mut registry = SessionRegistry::new();
        registry.add_client(session("c1", "d1", 100));
        registry
            .set_permission("c1", PermissionKind::Gamepad, true)
            .expect("grant");
        assert!(registry.get("c1").expect("c1").permissions.gamepad);
        assert_eq!(registry.get("c1").expect("c1").permissions.gamepad_slot, 1);
        assert!(registry.allows_gamepad("c1"));

        registry
            .set_permission("c1", PermissionKind::Gamepad, false)
            .expect("revoke");
        assert!(!registry.get("c1").expect("c1").permissions.gamepad);
        assert_eq!(registry.get("c1").expect("c1").permissions.gamepad_slot, 0);
        assert!(!registry.allows_gamepad("c1"));
    }

    #[test]
    fn gamepad_slots_auto_assign_up_to_four_and_reassign_on_revoke() {
        let mut registry = SessionRegistry::new();
        for index in 1..=5 {
            registry.add_client(session(&format!("c{index}"), &format!("d{index}"), 100));
        }
        for index in 1..=5 {
            registry
                .set_permission(&format!("c{index}"), PermissionKind::Gamepad, true)
                .expect("grant");
        }
        for index in 1..=4 {
            let slot = registry
                .get(&format!("c{index}"))
                .expect("client")
                .permissions
                .gamepad_slot;
            assert_eq!(slot, index as u8);
        }
        assert_eq!(
            registry.get("c5").expect("client").permissions.gamepad_slot,
            0
        );
        assert!(!registry.allows_gamepad("c5"));

        registry
            .set_permission("c2", PermissionKind::Gamepad, false)
            .expect("revoke");
        assert_eq!(
            registry.get("c5").expect("client").permissions.gamepad_slot,
            2
        );
        assert!(registry.allows_gamepad("c5"));
    }

    #[test]
    fn gamepad_slot_assignment_skips_reserved_physical_slots_and_swaps() {
        let mut registry = SessionRegistry::new();
        registry.set_reserved_gamepad_slots(0b0001);
        registry.add_client(session("c1", "d1", 100));
        registry.add_client(session("c2", "d2", 100));
        registry
            .set_permission("c1", PermissionKind::Gamepad, true)
            .expect("grant");
        registry
            .set_permission("c2", PermissionKind::Gamepad, true)
            .expect("grant");
        assert_eq!(registry.get("c1").expect("c1").permissions.gamepad_slot, 2);
        assert_eq!(registry.get("c2").expect("c2").permissions.gamepad_slot, 3);
        assert_eq!(
            registry.set_gamepad_slot("c1", 1),
            Err(SessionError::GamepadSlotReserved(1))
        );
        registry.set_gamepad_slot("c1", 3).expect("swap");
        assert_eq!(registry.get("c1").expect("c1").permissions.gamepad_slot, 3);
        assert_eq!(registry.get("c2").expect("c2").permissions.gamepad_slot, 2);
    }

    #[test]
    fn gamepad_mode_blocks_mouse_and_keyboard_until_desktop_mode() {
        let mut registry = SessionRegistry::new();
        registry.add_client(session("c1", "d1", 100));
        registry
            .set_permission("c1", PermissionKind::Mouse, true)
            .expect("grant");
        registry
            .set_permission("c1", PermissionKind::Keyboard, true)
            .expect("grant");
        registry
            .record_held_input("c1", HeldInput::Key("KeyA".into()))
            .expect("record");
        registry
            .record_held_input("c1", HeldInput::MouseButton(1))
            .expect("record");

        let released = registry
            .set_input_mode("c1", InputMode::Gamepad)
            .expect("mode");
        assert_eq!(released.len(), 2);
        assert!(!registry.allows_mouse("c1"));
        assert!(!registry.allows_keyboard("c1"));
        assert!(
            !registry
                .record_held_input("c1", HeldInput::Key("KeyB".into()))
                .expect("record")
        );

        registry
            .set_input_mode("c1", InputMode::Desktop)
            .expect("mode");
        assert!(registry.allows_mouse("c1"));
        assert!(registry.allows_keyboard("c1"));
    }
}
