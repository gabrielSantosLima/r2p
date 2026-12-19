use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

use crate::trust::Permissions;

/// Permission dimension toggled from the host UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionKind {
    Mouse,
    Keyboard,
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
}

/// In-memory multi-client session registry with permission and input-release rules.
#[derive(Debug, Clone, Default)]
pub struct SessionRegistry {
    clients: BTreeMap<String, ClientSession>,
    inputs_paused: bool,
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

    pub fn add_client(&mut self, session: ClientSession) {
        self.clients.insert(session.client_id.clone(), session);
    }

    /// Removes a client and returns any inputs that must be released.
    pub fn remove_client(&mut self, client_id: &str) -> Option<(ClientSession, Vec<HeldInput>)> {
        let mut session = self.clients.remove(client_id)?;
        let released = session.held_inputs.drain_all();
        Some((session, released))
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

        let client = self
            .clients
            .get_mut(client_id)
            .expect("client existence checked above");
        let before = client.permissions;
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
        update.changed = before != client.permissions;

        if !allowed && update.changed {
            let released = client.held_inputs.drain_all();
            if !released.is_empty() {
                update.released.push(ReleasedInputs {
                    client_id: client_id.to_owned(),
                    inputs: released,
                });
            }
        }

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
            && self
                .clients
                .get(client_id)
                .is_some_and(|client| !client.muted && client.permissions.mouse)
    }

    /// Returns whether a client may currently send keyboard events or text.
    pub fn allows_keyboard(&self, client_id: &str) -> bool {
        !self.inputs_paused
            && self
                .clients
                .get(client_id)
                .is_some_and(|client| !client.muted && client.permissions.keyboard)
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
        if client.muted {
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

        registry
            .set_permission("c1", PermissionKind::Gamepad, false)
            .expect("revoke");
        assert!(!registry.get("c1").expect("c1").permissions.gamepad);
        assert_eq!(registry.get("c1").expect("c1").permissions.gamepad_slot, 0);
    }
}
