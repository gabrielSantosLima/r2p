use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::CreationContext;
use eframe::egui::{self, Align, Color32, Frame, Layout, RichText, ScrollArea, Stroke, Vec2};
use r2p_core::gamepad::MAX_GAMEPAD_SLOTS;
use r2p_core::session::{InputMode, PermissionKind};
use r2p_core::trust::Permissions;
use r2p_core::{ConfigStore, HostConfig};
use r2p_protocol::PROTOCOL_MAJOR;

use crate::brand;
use crate::net::{
    ClientView, HostCommand, ServerConfig, ServerHandle, ServerUiState, start_server,
};
use crate::norte;
use crate::tray::{Tray, TrayAction};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HostTab {
    Session,
    Connected,
    Slots,
    Telemetry,
    Settings,
}

impl HostTab {
    const ALL: [HostTab; 5] = [
        Self::Session,
        Self::Connected,
        Self::Slots,
        Self::Telemetry,
        Self::Settings,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Session => "Session",
            Self::Connected => "Connected",
            Self::Slots => "Slots",
            Self::Telemetry => "Telemetry",
            Self::Settings => "Settings",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Session => "\u{E768}",
            Self::Connected => "\u{E8EA}",
            Self::Slots => "\u{E7FC}",
            Self::Telemetry => "\u{E701}",
            Self::Settings => "\u{E713}",
        }
    }

    fn stage(self) -> &'static str {
        match self {
            Self::Session => "M2",
            Self::Connected => "M2",
            Self::Slots => "M4",
            Self::Telemetry => "M3",
            Self::Settings => "M1",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Session => {
                "Host status, listening endpoint, media stream and global input pause."
            }
            Self::Connected => {
                "Approve pairing requests, manage clients, permissions and trusted devices."
            }
            Self::Slots => {
                "Virtual XInput gamepads, slot assignment, rumble and per-slot controls."
            }
            Self::Telemetry => "Streaming telemetry and diagnostics arrive in M5.",
            Self::Settings => "Host configuration is available now and persists locally.",
        }
    }

    fn planned(self) -> &'static [&'static str] {
        match self {
            Self::Slots => &[],
            Self::Telemetry => &[
                "Control RTT, packet loss and input queue depth",
                "Encode/decode FPS, bitrate and end-to-end latency",
                "Local structured logs and diagnostics export",
            ],
            _ => &[],
        }
    }
}

pub struct HostApp {
    config: HostConfig,
    store: ConfigStore,
    tab: HostTab,
    tray: Option<Tray>,
    allow_close: bool,
    config_error: Option<String>,
    last_saved: Option<Instant>,
    server: ServerHandle,
}

impl HostApp {
    pub fn new(cc: &CreationContext<'_>, config: HostConfig, store: ConfigStore) -> Self {
        norte::apply(&cc.egui_ctx);

        let tray = match tray_icon::Icon::from_rgba(brand::icon_rgba(32), 32, 32) {
            Ok(icon) => match Tray::new(icon, &cc.egui_ctx) {
                Ok(tray) => Some(tray),
                Err(err) => {
                    tracing::warn!(event = "tray_init_error", error = %err, "tray icon unavailable");
                    None
                }
            },
            Err(err) => {
                tracing::warn!(event = "tray_icon_error", error = %err, "tray icon unavailable");
                None
            }
        };

        let repaint_ctx = cc.egui_ctx.clone();
        let repaint: Arc<dyn Fn() + Send + Sync> = Arc::new(move || repaint_ctx.request_repaint());
        let server = start_server(ServerConfig::from_host_config(&config), Some(repaint));

        Self {
            config,
            store,
            tab: HostTab::Session,
            tray,
            allow_close: false,
            config_error: None,
            last_saved: None,
            server,
        }
    }

    fn save_config(&mut self) {
        match self.store.save(&self.config) {
            Ok(()) => {
                self.config_error = None;
                self.last_saved = Some(Instant::now());
                tracing::info!(
                    event = "config_saved",
                    path = %self.store.path().display(),
                    minimize_to_tray_on_close = self.config.minimize_to_tray_on_close,
                    "host config saved"
                );
            }
            Err(err) => {
                self.config_error = Some(err.to_string());
                tracing::error!(event = "config_save_error", error = %err);
            }
        }
    }

    fn handle_tray(&mut self, ctx: &egui::Context) {
        let actions = self.tray.as_ref().map(Tray::poll).unwrap_or_default();
        for action in actions {
            match action {
                TrayAction::Open => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    tracing::info!(event = "tray_open");
                }
                TrayAction::Quit => {
                    tracing::info!(event = "tray_quit");
                    self.allow_close = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    fn side_panel(&mut self, root: &mut egui::Ui) {
        egui::Panel::left("host-nav")
            .resizable(false)
            .exact_size(236.0)
            .frame(
                Frame::new()
                    .fill(norte::SURFACE)
                    .inner_margin(16)
                    .stroke(Stroke::new(1.0, norte::BORDER)),
            )
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    brand::mark_widget(ui, 32.0);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("r2p").size(20.0).strong());
                        ui.label(RichText::new("host").size(12.0).color(norte::TEXT_MUTED));
                    });
                });

                ui.add_space(24.0);
                ui.label(
                    RichText::new("NAVIGATION")
                        .size(11.0)
                        .strong()
                        .color(norte::TEXT_MUTED),
                );
                ui.add_space(4.0);

                for tab in HostTab::ALL {
                    let selected = self.tab == tab;
                    let fill = if selected {
                        Color32::from_rgba_unmultiplied(0x47, 0x9E, 0xF5, 32)
                    } else {
                        Color32::TRANSPARENT
                    };
                    let stroke = if selected {
                        Stroke::new(1.0, norte::ACCENT)
                    } else {
                        Stroke::new(1.0, Color32::TRANSPARENT)
                    };
                    let text_color = if selected {
                        norte::TEXT
                    } else {
                        norte::TEXT_MUTED
                    };
                    let text = RichText::new(format!("{}  {}", tab.icon(), tab.label()))
                        .size(14.0)
                        .color(text_color);
                    let button = egui::Button::new(text)
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(6)
                        .min_size(Vec2::new(ui.available_width(), 40.0));
                    if ui.add(button).clicked() {
                        self.tab = tab;
                    }
                }

                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.label(
                        RichText::new("Foundation shell · M2")
                            .size(11.0)
                            .color(norte::TEXT_MUTED),
                    );
                    ui.label(
                        RichText::new(format!(
                            "v{} · protocol v{}",
                            r2p_core::HOST_VERSION,
                            PROTOCOL_MAJOR
                        ))
                        .size(11.0)
                        .color(norte::TEXT_MUTED),
                    );
                });
            });
    }

    fn central_panel(&mut self, root: &mut egui::Ui, snapshot: &ServerUiState) {
        egui::CentralPanel::default()
            .frame(Frame::new().fill(norte::BG).inner_margin(24))
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(self.tab.label()).size(28.0).strong());
                        ui.label(
                            RichText::new(self.tab.description())
                                .size(13.0)
                                .color(norte::TEXT_MUTED),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        badge(ui, "M2 · FOUNDATION", norte::ACCENT);
                    });
                });

                ui.add_space(20.0);

                ScrollArea::vertical().show(ui, |ui| match self.tab {
                    HostTab::Session => self.session_ui(ui, snapshot),
                    HostTab::Connected => self.connected_ui(ui, snapshot),
                    HostTab::Slots => self.slots_ui(ui, snapshot),
                    HostTab::Settings => self.settings_ui(ui, snapshot),
                    HostTab::Telemetry => self.placeholder_ui(ui),
                });
            });
    }

    fn session_ui(&mut self, ui: &mut egui::Ui, snapshot: &ServerUiState) {
        if let Some(error) = &snapshot.error {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(0xF2, 0x6E, 0x6E, 24))
                .stroke(Stroke::new(1.0, norte::DANGER))
                .corner_radius(8)
                .inner_margin(14)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("Host server error: {error}"))
                            .size(13.0)
                            .color(norte::DANGER),
                    );
                });
            ui.add_space(12.0);
        }

        card(ui, |ui| {
            ui.horizontal(|ui| {
                let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                let (color, label) = if snapshot.listening {
                    (norte::SUCCESS, "Listening")
                } else {
                    (norte::WARNING, "Starting or stopped")
                };
                ui.painter().circle_filled(dot_rect.center(), 5.0, color);
                ui.label(RichText::new(label).size(18.0).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    badge(ui, "M2", norte::ACCENT);
                });
            });
            ui.add_space(10.0);

            info_row(ui, "Listen address", &snapshot.listen_addr);
            info_row(ui, "Host name", &snapshot.host_name);
            info_row(ui, "Host ID", &snapshot.host_id);
            info_row(
                ui,
                "Protocol",
                &format!("{PROTOCOL_MAJOR}.0.0 · Protobuf v1"),
            );
            info_row(ui, "Discovery", "_r2p._tcp.local. (mDNS/DNS-SD)");
            info_row(
                ui,
                "Active clients",
                &format!("{} connected", snapshot.clients.len()),
            );

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                let pause_label = if snapshot.inputs_paused {
                    "Resume all remote inputs"
                } else {
                    "Pause all remote inputs"
                };
                let button = egui::Button::new(RichText::new(pause_label).size(14.0))
                    .fill(if snapshot.inputs_paused {
                        norte::SUCCESS
                    } else {
                        norte::SURFACE_RAISED
                    })
                    .stroke(Stroke::new(
                        1.0,
                        if snapshot.inputs_paused {
                            norte::SUCCESS
                        } else {
                            norte::BORDER_STRONG
                        },
                    ))
                    .corner_radius(6);
                if ui.add(button).clicked() {
                    self.server
                        .send(HostCommand::SetInputsPaused(!snapshot.inputs_paused));
                }
                if snapshot.inputs_paused {
                    ui.label(
                        RichText::new(
                            "All remote inputs are paused and held inputs were released.",
                        )
                        .size(12.0)
                        .color(norte::WARNING),
                    );
                }
            });
        });

        ui.add_space(16.0);

        if let Some(error) = &snapshot.media_error {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(0xF2, 0x6E, 0x6E, 24))
                .stroke(Stroke::new(1.0, norte::DANGER))
                .corner_radius(8)
                .inner_margin(14)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("Media pipeline error: {error}"))
                            .size(13.0)
                            .color(norte::DANGER),
                    );
                });
            ui.add_space(12.0);
        }

        card(ui, |ui| {
            ui.horizontal(|ui| {
                let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                let (color, label) = if snapshot.media_active {
                    (norte::SUCCESS, "Media streaming")
                } else {
                    (norte::TEXT_MUTED, "Media idle")
                };
                ui.painter().circle_filled(dot_rect.center(), 5.0, color);
                ui.label(RichText::new(label).size(18.0).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    badge(ui, "M3", norte::ACCENT);
                });
            });
            ui.add_space(10.0);
            info_row(ui, "Video", "1920×1080 @ 60 fps · H.264");
            info_row(ui, "Audio", "Opus 48 kHz stereo · WASAPI loopback");
            info_row(ui, "UDP endpoints", &snapshot.media_endpoints.to_string());
            info_row(
                ui,
                "Video bitrate",
                &format_bitrate(snapshot.media_bitrate_bps),
            );
            info_row(
                ui,
                "Client feedback",
                &format!(
                    "{} fps · {}% loss · {} ms RTT",
                    snapshot.media_decoded_fps,
                    snapshot.media_loss_permille as f32 / 10.0,
                    snapshot.media_rtt_ms
                ),
            );
            info_row(
                ui,
                "Sent",
                &format!(
                    "{} frames · {} packets",
                    snapshot.media_frames_sent, snapshot.media_packets_sent
                ),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(
                    "The stream starts when a connected client requests media over the authenticated session. Video and audio travel over encrypted UDP.",
                )
                .size(12.0)
                .color(norte::TEXT_MUTED),
            );
        });

        ui.add_space(16.0);

        card(ui, |ui| {
            ui.label(RichText::new("Pairing and sessions").size(18.0).strong());
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Clients discover this host over mDNS or connect by IP. New devices pair with a six-digit PIN shown in Connected; trusted devices reconnect with their EC P-256 key.",
                )
                .size(13.0)
                .color(norte::TEXT_MUTED),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if snapshot.pending_pairing.is_some() {
                    badge(ui, "PAIRING REQUEST PENDING", norte::WARNING);
                } else {
                    badge(ui, "NO PENDING PAIRING", norte::BORDER_STRONG);
                }
                badge(
                    ui,
                    &format!("{} TRUSTED DEVICES", snapshot.trusted_devices.len()),
                    norte::INFO,
                );
            });
        });
    }

    fn connected_ui(&mut self, ui: &mut egui::Ui, snapshot: &ServerUiState) {
        if snapshot.inputs_paused {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(0xF2, 0xC9, 0x4C, 24))
                .stroke(Stroke::new(1.0, norte::WARNING))
                .corner_radius(8)
                .inner_margin(12)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(
                            "All remote inputs are paused. Resume them from the Session tab.",
                        )
                        .size(13.0)
                        .color(norte::WARNING),
                    );
                });
            ui.add_space(12.0);
        }

        if let Some(pending) = &snapshot.pending_pairing {
            Frame::new()
                .fill(norte::SURFACE)
                .stroke(Stroke::new(1.0, norte::ACCENT))
                .corner_radius(10)
                .inner_margin(20)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Pairing request").size(18.0).strong());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            badge(
                                ui,
                                &format!("EXPIRES IN {}s", pending.expires_in_secs),
                                norte::WARNING,
                            );
                        });
                    });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!(
                            "{} · {} · {}",
                            pending.device_name, pending.platform, pending.address
                        ))
                        .size(13.0)
                        .color(norte::TEXT_MUTED),
                    );
                    ui.label(
                        RichText::new(format!("Device ID: {}", pending.device_id))
                            .size(12.0)
                            .monospace()
                            .color(norte::TEXT_MUTED),
                    );
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        Frame::new()
                            .fill(norte::ACCENT)
                            .corner_radius(8)
                            .inner_margin(egui::Margin::symmetric(18, 10))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(&pending.pin)
                                        .size(36.0)
                                        .strong()
                                        .monospace()
                                        .color(norte::ACCENT_CONTRAST),
                                );
                            });
                        ui.add_space(12.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(
                                    "Type this six-digit PIN on the device to approve pairing.",
                                )
                                .size(13.0),
                            );
                            ui.label(
                                RichText::new("Never share the PIN outside this local network.")
                                    .size(12.0)
                                    .color(norte::TEXT_MUTED),
                            );
                        });
                    });
                    ui.add_space(12.0);
                    let reject =
                        egui::Button::new(RichText::new("Reject request").color(norte::DANGER))
                            .fill(norte::SURFACE_RAISED)
                            .stroke(Stroke::new(1.0, norte::DANGER))
                            .corner_radius(6);
                    if ui.add(reject).clicked() {
                        self.server.send(HostCommand::RejectPairing {
                            pairing_id: pending.pairing_id.clone(),
                        });
                    }
                });
            ui.add_space(16.0);
        }

        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Connected clients").size(18.0).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    badge(
                        ui,
                        &format!("{} CONNECTED", snapshot.clients.len()),
                        norte::SUCCESS,
                    );
                });
            });
            ui.add_space(8.0);

            if snapshot.clients.is_empty() {
                ui.label(
                    RichText::new(
                        "No clients connected. Pair a device from the Android client or wait for a trusted device to reconnect.",
                    )
                    .size(13.0)
                    .color(norte::TEXT_MUTED),
                );
            } else {
                for client in &snapshot.clients {
                    self.client_card(ui, client, snapshot);
                    ui.add_space(10.0);
                }
            }
        });

        ui.add_space(16.0);

        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Trusted devices").size(18.0).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    badge(
                        ui,
                        &format!("{} TRUSTED", snapshot.trusted_devices.len()),
                        norte::INFO,
                    );
                });
            });
            ui.add_space(8.0);

            if snapshot.trusted_devices.is_empty() {
                ui.label(
                    RichText::new(
                        "No trusted devices yet. A successful PIN pairing adds one here.",
                    )
                    .size(13.0)
                    .color(norte::TEXT_MUTED),
                );
            } else {
                for device in &snapshot.trusted_devices {
                    Frame::new()
                        .fill(norte::SURFACE_OVERLAY)
                        .stroke(Stroke::new(1.0, norte::BORDER))
                        .corner_radius(8)
                        .inner_margin(14)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(&device.display_name).size(15.0).strong(),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{} · {} · {}",
                                            device.device_id,
                                            device.platform,
                                            permissions_summary(device.permissions)
                                        ))
                                        .size(12.0)
                                        .color(norte::TEXT_MUTED),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let revoke = egui::Button::new(
                                        RichText::new("Revoke").color(norte::DANGER),
                                    )
                                    .fill(norte::SURFACE_RAISED)
                                    .stroke(Stroke::new(1.0, norte::DANGER))
                                    .corner_radius(6);
                                    if ui.add(revoke).clicked() {
                                        self.server.send(HostCommand::RevokeDevice {
                                            device_id: device.device_id.clone(),
                                        });
                                    }
                                    if device.connected {
                                        badge(ui, "CONNECTED", norte::SUCCESS);
                                    } else {
                                        badge(ui, "OFFLINE", norte::BORDER_STRONG);
                                    }
                                });
                            });
                        });
                    ui.add_space(8.0);
                }
            }
        });
    }

    fn client_card(&mut self, ui: &mut egui::Ui, client: &ClientView, snapshot: &ServerUiState) {
        let inputs_paused = snapshot.inputs_paused;
        Frame::new()
            .fill(norte::SURFACE_OVERLAY)
            .stroke(Stroke::new(1.0, norte::BORDER))
            .corner_radius(8)
            .inner_margin(14)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&client.display_name).size(15.0).strong());
                            if client.muted {
                                badge(ui, "MUTED", norte::WARNING);
                            }
                            if inputs_paused {
                                badge(ui, "PAUSED", norte::WARNING);
                            }
                            if client.input_mode == InputMode::Gamepad {
                                badge(ui, "GAMEPAD MODE", norte::ACCENT);
                            }
                        });
                        ui.label(
                            RichText::new(format!(
                                "{} · {} · {}",
                                client.platform, client.address, client.device_id
                            ))
                            .size(12.0)
                            .color(norte::TEXT_MUTED),
                        );
                        ui.label(
                            RichText::new(format!(
                                "Connected {} · last heartbeat {}s ago · held inputs: {}",
                                format_duration(client.connected_secs),
                                client.last_seen_secs_ago,
                                client.held_input_count
                            ))
                            .size(12.0)
                            .color(norte::TEXT_MUTED),
                        );
                    });
                });

                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    if permission_button(ui, "G Gamepad", client.permissions.gamepad).clicked() {
                        self.server.send(HostCommand::SetPermission {
                            client_id: client.client_id.clone(),
                            kind: PermissionKind::Gamepad,
                            allowed: !client.permissions.gamepad,
                        });
                    }
                    if permission_button(ui, "M Mouse", client.permissions.mouse).clicked() {
                        self.server.send(HostCommand::SetPermission {
                            client_id: client.client_id.clone(),
                            kind: PermissionKind::Mouse,
                            allowed: !client.permissions.mouse,
                        });
                    }
                    if permission_button(ui, "K Keyboard", client.permissions.keyboard).clicked() {
                        self.server.send(HostCommand::SetPermission {
                            client_id: client.client_id.clone(),
                            kind: PermissionKind::Keyboard,
                            allowed: !client.permissions.keyboard,
                        });
                    }
                });
                if client.permissions.gamepad {
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        let slot_label = if client.permissions.gamepad_slot == 0 {
                            "Gamepad slot: unassigned".to_owned()
                        } else {
                            format!("Gamepad slot: P{}", client.permissions.gamepad_slot)
                        };
                        ui.label(
                            RichText::new(slot_label)
                                .size(12.0)
                                .color(norte::TEXT_MUTED),
                        );
                        for slot in 1..=MAX_GAMEPAD_SLOTS {
                            let reserved =
                                snapshot.gamepad.physical_mask & (1 << (slot - 1)) != 0;
                            let active = client.permissions.gamepad_slot == slot;
                            let response =
                                slot_button(ui, &format!("P{slot}"), active, !reserved);
                            if response.clicked() && !active {
                                self.server.send(HostCommand::SetGamepadSlot {
                                    client_id: client.client_id.clone(),
                                    slot,
                                });
                            }
                        }
                    });
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let mute_label = if client.muted { "Unmute" } else { "Mute" };
                    if ui
                        .add(
                            egui::Button::new(RichText::new(mute_label).size(13.0))
                                .fill(norte::SURFACE_RAISED)
                                .stroke(Stroke::new(1.0, norte::BORDER_STRONG))
                                .corner_radius(6),
                        )
                        .clicked()
                    {
                        self.server.send(HostCommand::SetMuted {
                            client_id: client.client_id.clone(),
                            muted: !client.muted,
                        });
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Kick").size(13.0).color(norte::DANGER))
                                .fill(norte::SURFACE_RAISED)
                                .stroke(Stroke::new(1.0, norte::DANGER))
                                .corner_radius(6),
                        )
                        .clicked()
                    {
                        self.server.send(HostCommand::Kick {
                            client_id: client.client_id.clone(),
                        });
                    }
                    ui.label(
                        RichText::new(
                            "Mouse and keyboard have a single owner; granting one to this client revokes them from others.",
                        )
                        .size(11.0)
                        .color(norte::TEXT_MUTED),
                    );
                });
            });
    }

    fn slots_ui(&mut self, ui: &mut egui::Ui, snapshot: &ServerUiState) {
        if snapshot.inputs_paused {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(0xF2, 0xC9, 0x4C, 24))
                .stroke(Stroke::new(1.0, norte::WARNING))
                .corner_radius(8)
                .inner_margin(12)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(
                            "All remote inputs are paused. Gamepads are neutral until resumed.",
                        )
                        .size(13.0)
                        .color(norte::WARNING),
                    );
                });
            ui.add_space(12.0);
        }

        if let Some(error) = &snapshot.gamepad.error {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(0xF2, 0x6E, 0x6E, 24))
                .stroke(Stroke::new(1.0, norte::DANGER))
                .corner_radius(8)
                .inner_margin(14)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("Gamepad helper error: {error}"))
                            .size(13.0)
                            .color(norte::DANGER),
                    );
                });
            ui.add_space(12.0);
        }

        card(ui, |ui| {
            ui.horizontal(|ui| {
                let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                let (color, label) = if snapshot.gamepad.helper_running {
                    (norte::SUCCESS, "Gamepad helper running")
                } else {
                    (norte::TEXT_MUTED, "Gamepad helper idle")
                };
                ui.painter().circle_filled(dot_rect.center(), 5.0, color);
                ui.label(RichText::new(label).size(18.0).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    badge(ui, "M4", norte::ACCENT);
                });
            });
            ui.add_space(10.0);
            info_row(
                ui,
                "Backend",
                "HIDMaestro · Xbox 360 Controller (Wired) · elevated helper",
            );
            let physical = slot_list(snapshot.gamepad.physical_mask);
            info_row(
                ui,
                "Physical controllers",
                if physical.is_empty() {
                    "None detected"
                } else {
                    &physical
                },
            );
            let active = if snapshot.gamepad.controllers.is_empty() {
                "None".to_owned()
            } else {
                snapshot
                    .gamepad
                    .controllers
                    .iter()
                    .map(|slot| format!("P{slot}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            info_row(ui, "Active controllers", &active);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let retry = egui::Button::new(RichText::new("Retry gamepad helper").size(13.0))
                    .fill(norte::SURFACE_RAISED)
                    .stroke(Stroke::new(1.0, norte::BORDER_STRONG))
                    .corner_radius(6);
                if ui.add(retry).clicked() {
                    self.server.send(HostCommand::RestartGamepadHelper);
                }
                ui.label(
                    RichText::new(
                        "The helper starts elevated through UAC when a client enters gamepad mode and exits when the last controller is removed.",
                    )
                    .size(11.0)
                    .color(norte::TEXT_MUTED),
                );
            });
        });

        ui.add_space(16.0);

        for slot in 1..=MAX_GAMEPAD_SLOTS {
            let reserved = snapshot.gamepad.physical_mask & (1 << (slot - 1)) != 0;
            let owner = snapshot.clients.iter().find(|client| {
                client.permissions.gamepad && client.permissions.gamepad_slot == slot
            });
            Frame::new()
                .fill(norte::SURFACE_OVERLAY)
                .stroke(Stroke::new(1.0, norte::BORDER))
                .corner_radius(8)
                .inner_margin(14)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        badge(ui, &format!("P{slot}"), norte::ACCENT);
                        if reserved {
                            ui.label(
                                RichText::new("Occupied by a physical controller")
                                    .size(15.0)
                                    .strong(),
                            );
                        } else if let Some(client) = owner {
                            ui.label(RichText::new(&client.display_name).size(15.0).strong());
                            if client.input_mode == InputMode::Gamepad {
                                badge(ui, "GAMEPAD MODE", norte::ACCENT);
                            }
                            if client.muted {
                                badge(ui, "MUTED", norte::WARNING);
                            }
                            if client.permissions.gamepad {
                                let controller_ready = snapshot.gamepad.controllers.contains(&slot);
                                if controller_ready {
                                    badge(ui, "CONTROLLER READY", norte::SUCCESS);
                                } else if client.input_mode == InputMode::Gamepad {
                                    badge(ui, "STARTING HELPER", norte::INFO);
                                } else {
                                    badge(ui, "WAITING FOR GAMEPAD MODE", norte::BORDER_STRONG);
                                }
                            }
                        } else {
                            ui.label(RichText::new("Free slot").size(15.0).strong());
                        }
                    });
                    if let Some(client) = owner {
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            let mute_label = if client.muted { "Unmute" } else { "Mute" };
                            if ui
                                .add(
                                    egui::Button::new(RichText::new(mute_label).size(12.0))
                                        .fill(norte::SURFACE_RAISED)
                                        .stroke(Stroke::new(1.0, norte::BORDER_STRONG))
                                        .corner_radius(6),
                                )
                                .clicked()
                            {
                                self.server.send(HostCommand::SetMuted {
                                    client_id: client.client_id.clone(),
                                    muted: !client.muted,
                                });
                            }
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Revoke gamepad")
                                            .size(12.0)
                                            .color(norte::DANGER),
                                    )
                                    .fill(norte::SURFACE_RAISED)
                                    .stroke(Stroke::new(1.0, norte::DANGER))
                                    .corner_radius(6),
                                )
                                .clicked()
                            {
                                self.server.send(HostCommand::SetPermission {
                                    client_id: client.client_id.clone(),
                                    kind: PermissionKind::Gamepad,
                                    allowed: false,
                                });
                            }
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Disconnect").size(12.0).color(norte::DANGER),
                                    )
                                    .fill(norte::SURFACE_RAISED)
                                    .stroke(Stroke::new(1.0, norte::DANGER))
                                    .corner_radius(6),
                                )
                                .clicked()
                            {
                                self.server.send(HostCommand::Kick {
                                    client_id: client.client_id.clone(),
                                });
                            }
                        });
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new("Reassign to:")
                                    .size(12.0)
                                    .color(norte::TEXT_MUTED),
                            );
                            for target in 1..=MAX_GAMEPAD_SLOTS {
                                let target_reserved =
                                    snapshot.gamepad.physical_mask & (1 << (target - 1)) != 0;
                                let active = target == slot;
                                let response = slot_button(
                                    ui,
                                    &format!("P{target}"),
                                    active,
                                    !target_reserved,
                                );
                                if response.clicked() && !active {
                                    self.server.send(HostCommand::SetGamepadSlot {
                                        client_id: client.client_id.clone(),
                                        slot: target,
                                    });
                                }
                            }
                        });
                    }
                });
            ui.add_space(8.0);
        }

        let waiting: Vec<&ClientView> = snapshot
            .clients
            .iter()
            .filter(|client| client.permissions.gamepad && client.permissions.gamepad_slot == 0)
            .collect();
        if !waiting.is_empty() {
            card(ui, |ui| {
                ui.label(RichText::new("Waiting for a free slot").size(15.0).strong());
                ui.add_space(4.0);
                for client in waiting {
                    ui.label(
                        RichText::new(format!(
                            "{} · gamepad permission granted, no slot available",
                            client.display_name
                        ))
                        .size(12.0)
                        .color(norte::TEXT_MUTED),
                    );
                }
            });
        }
    }

    fn placeholder_ui(&self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(56.0), egui::Sense::hover());
                ui.painter().rect_filled(
                    rect,
                    10,
                    Color32::from_rgba_unmultiplied(0x47, 0x9E, 0xF5, 28),
                );
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    self.tab.icon(),
                    egui::FontId::new(26.0, norte::icon_font()),
                    norte::ACCENT,
                );
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(self.tab.label()).size(18.0).strong());
                    ui.label(
                        RichText::new(self.tab.description())
                            .size(13.0)
                            .color(norte::TEXT_MUTED),
                    );
                });
            });

            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("PLANNED SCOPE")
                        .size(11.0)
                        .strong()
                        .color(norte::TEXT_MUTED),
                );
                badge(ui, &format!("ARRIVES IN {}", self.tab.stage()), norte::INFO);
            });
            ui.add_space(8.0);

            for item in self.tab.planned() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("•").color(norte::ACCENT));
                    ui.label(RichText::new(*item).size(14.0));
                });
            }

            ui.add_space(12.0);
            ui.label(
                RichText::new(
                    "This screen is a placeholder; the feature is planned for a later milestone.",
                )
                .size(12.0)
                .color(norte::TEXT_MUTED),
            );
        });
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui, snapshot: &ServerUiState) {
        card(ui, |ui| {
            ui.label(RichText::new("Host identity").size(18.0).strong());
            ui.label(
                RichText::new("Saved locally to the host config file.")
                    .size(13.0)
                    .color(norte::TEXT_MUTED),
            );
            ui.add_space(12.0);

            ui.horizontal(|ui| {
                ui.label("Display name");
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.config.display_name).desired_width(280.0),
                );
                if response.changed() {
                    self.save_config();
                    self.server.send(HostCommand::UpdateDisplayName(
                        self.config.display_name.clone(),
                    ));
                }
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Listen port");
                let response =
                    ui.add(egui::DragValue::new(&mut self.config.listen_port).range(1024..=65535));
                if response.changed() {
                    self.save_config();
                }
                ui.label(
                    RichText::new("applies after restarting the host")
                        .size(12.0)
                        .color(norte::TEXT_MUTED),
                );
            });

            ui.add_space(12.0);
            if ui
                .checkbox(
                    &mut self.config.minimize_to_tray_on_close,
                    "Minimize to tray when closing the window",
                )
                .changed()
            {
                self.save_config();
            }
            ui.label(
                RichText::new(
                    "Enabled by default. When disabled, closing the window exits r2p Host.",
                )
                .size(12.0)
                .color(norte::TEXT_MUTED),
            );

            if let Some(error) = &self.config_error {
                ui.add_space(8.0);
                ui.label(RichText::new(error).size(12.0).color(norte::DANGER));
            } else if let Some(saved) = self.last_saved
                && saved.elapsed() < Duration::from_secs(3)
            {
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Saved")
                        .size(12.0)
                        .strong()
                        .color(norte::SUCCESS),
                );
                ui.ctx().request_repaint_after(Duration::from_millis(500));
            }
        });

        ui.add_space(16.0);

        card(ui, |ui| {
            ui.label(RichText::new("Appearance").size(18.0).strong());
            ui.label(
                RichText::new("Norte tokens applied to the host window.")
                    .size(13.0)
                    .color(norte::TEXT_MUTED),
            );
            ui.add_space(12.0);

            let swatches = [
                ("bg", norte::BG),
                ("surface", norte::SURFACE),
                ("surface-raised", norte::SURFACE_RAISED),
                ("border", norte::BORDER),
                ("text", norte::TEXT),
                ("text-muted", norte::TEXT_MUTED),
                ("accent", norte::ACCENT),
                ("accent-strong", norte::ACCENT_STRONG),
                ("success", norte::SUCCESS),
                ("warning", norte::WARNING),
                ("danger", norte::DANGER),
                ("info", norte::INFO),
            ];

            ui.horizontal_wrapped(|ui| {
                for (name, color) in swatches {
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 4, color);
                        ui.painter().rect_stroke(
                            rect,
                            4,
                            Stroke::new(1.0, norte::BORDER_STRONG),
                            egui::StrokeKind::Inside,
                        );
                        ui.label(
                            RichText::new(format!(
                                "{name} #{:02X}{:02X}{:02X}",
                                color.r(),
                                color.g(),
                                color.b()
                            ))
                            .size(12.0)
                            .color(norte::TEXT_MUTED),
                        );
                    });
                }
            });
        });

        ui.add_space(16.0);

        card(ui, |ui| {
            ui.label(RichText::new("Storage and versions").size(18.0).strong());
            ui.add_space(10.0);
            let rows = [
                ("Config file", self.store.path().display().to_string()),
                (
                    "Log directory",
                    r2p_core::paths::log_dir().display().to_string(),
                ),
                ("Host ID", snapshot.host_id.clone()),
                ("Host version", r2p_core::HOST_VERSION.to_owned()),
                (
                    "Protocol version",
                    format!("{PROTOCOL_MAJOR}.0.0 (Protobuf v1)"),
                ),
                ("Input backend", r2p_input_windows::BACKEND.to_owned()),
                ("Media backend", r2p_media_windows::BACKEND.to_owned()),
            ];
            for (label, value) in rows {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{label}:"))
                            .size(13.0)
                            .color(norte::TEXT_MUTED),
                    );
                    ui.label(RichText::new(value).monospace().size(12.5));
                });
            }
        });
    }
}

impl eframe::App for HostApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_tray(ctx);

        let close_requested = ctx.input(|input| input.viewport().close_requested());
        if close_requested && !self.allow_close && self.config.minimize_to_tray_on_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            tracing::info!(event = "window_hidden_to_tray");
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let snapshot = self.server.snapshot();
        if snapshot.pending_pairing.is_some() || !snapshot.clients.is_empty() {
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
        self.side_panel(ui);
        self.central_panel(ui, &snapshot);
    }
}

fn card(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    Frame::new()
        .fill(norte::SURFACE)
        .stroke(Stroke::new(1.0, norte::BORDER))
        .corner_radius(10)
        .inner_margin(20)
        .show(ui, add_contents);
}

fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(
            color.r(),
            color.g(),
            color.b(),
            24,
        ))
        .stroke(Stroke::new(1.0, color))
        .corner_radius(255)
        .inner_margin(egui::Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(color));
        });
}

fn info_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{label}:"))
                .size(13.0)
                .color(norte::TEXT_MUTED),
        );
        ui.label(RichText::new(value).size(13.0).monospace());
    });
}

fn permission_button(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let (fill, stroke, text_color) = if active {
        (
            Color32::from_rgba_unmultiplied(0x62, 0xD9, 0x8B, 36),
            norte::SUCCESS,
            norte::SUCCESS,
        )
    } else {
        (
            norte::SURFACE_RAISED,
            norte::BORDER_STRONG,
            norte::TEXT_MUTED,
        )
    };
    ui.add(
        egui::Button::new(RichText::new(label).size(13.0).color(text_color))
            .fill(fill)
            .stroke(Stroke::new(1.0, stroke))
            .corner_radius(6),
    )
}

fn slot_button(ui: &mut egui::Ui, label: &str, active: bool, enabled: bool) -> egui::Response {
    let (fill, stroke, text_color) = if active {
        (norte::ACCENT, norte::ACCENT, norte::ACCENT_CONTRAST)
    } else if enabled {
        (norte::SURFACE_RAISED, norte::BORDER_STRONG, norte::TEXT)
    } else {
        (norte::SURFACE, norte::BORDER, norte::TEXT_MUTED)
    };
    let button = egui::Button::new(RichText::new(label).size(12.0).color(text_color))
        .fill(fill)
        .stroke(Stroke::new(1.0, stroke))
        .corner_radius(6);
    ui.add_enabled(enabled || active, button)
}

fn slot_list(mask: u8) -> String {
    (1..=MAX_GAMEPAD_SLOTS)
        .filter(|slot| mask & (1 << (slot - 1)) != 0)
        .map(|slot| format!("P{slot}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn permissions_summary(permissions: Permissions) -> String {
    let mut parts: Vec<String> = Vec::new();
    if permissions.mouse {
        parts.push("Mouse".to_owned());
    }
    if permissions.keyboard {
        parts.push("Keyboard".to_owned());
    }
    if permissions.gamepad {
        if permissions.gamepad_slot > 0 {
            parts.push(format!("Gamepad P{}", permissions.gamepad_slot));
        } else {
            parts.push("Gamepad".to_owned());
        }
    }
    if parts.is_empty() {
        "No input permissions".to_owned()
    } else {
        parts.join(", ")
    }
}

fn format_duration(seconds: u64) -> String {
    if seconds < 60 {
        format!("{seconds}s")
    } else if seconds < 3600 {
        format!("{}m {:02}s", seconds / 60, seconds % 60)
    } else {
        format!("{}h {:02}m", seconds / 3600, (seconds % 3600) / 60)
    }
}

fn format_bitrate(bits_per_second: u32) -> String {
    format!("{:.1} Mbps", bits_per_second as f32 / 1_000_000.0)
}
