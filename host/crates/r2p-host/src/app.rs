use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::CreationContext;
use eframe::egui::{self, Align, Color32, Frame, Layout, RichText, ScrollArea, Stroke, Vec2};
use r2p_core::gamepad::MAX_GAMEPAD_SLOTS;
use r2p_core::session::{InputMode, PermissionKind};
use r2p_core::trust::Permissions;
use r2p_core::{ConfigStore, HostConfig};

use crate::brand;
use crate::net::{
    ClientView, HostCommand, ServerConfig, ServerHandle, ServerUiState, start_server,
};
use crate::norte;
use crate::qr;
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
    qr_texture: Option<(String, egui::TextureHandle)>,
    qr_address: Option<String>,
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
            qr_texture: None,
            qr_address: None,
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

    fn side_panel(&mut self, root: &mut egui::Ui, snapshot: &ServerUiState) {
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
                    ui.label(RichText::new("r2p").size(20.0).strong());
                });

                ui.add_space(24.0);
                for tab in HostTab::ALL {
                    let selected = self.tab == tab;
                    let label = format!("{}  {}", tab.icon(), tab.label());
                    if styled_button(
                        ui,
                        &label,
                        14.0,
                        ButtonPalette::sidebar(selected),
                        Some(Vec2::new(ui.available_width(), 40.0)),
                    )
                    .clicked()
                    {
                        self.tab = tab;
                    }
                }

                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.label(
                        RichText::new(format!("v{}", r2p_core::HOST_VERSION))
                            .size(11.0)
                            .color(norte::TEXT_MUTED),
                    );
                    ui.add_space(8.0);
                    let (pause_label, palette) = if snapshot.inputs_paused {
                        ("Resume inputs", ButtonPalette::success())
                    } else {
                        ("Pause inputs", ButtonPalette::neutral())
                    };
                    if styled_button(
                        ui,
                        pause_label,
                        13.0,
                        palette,
                        Some(Vec2::new(ui.available_width(), 34.0)),
                    )
                    .clicked()
                    {
                        self.server
                            .send(HostCommand::SetInputsPaused(!snapshot.inputs_paused));
                    }
                });
            });
    }

    fn central_panel(&mut self, root: &mut egui::Ui, snapshot: &ServerUiState) {
        egui::CentralPanel::default()
            .frame(Frame::new().fill(norte::BG).inner_margin(20))
            .show(root, |ui| {
                ui.label(RichText::new(self.tab.label()).size(28.0).strong());
                ui.add_space(12.0);

                ScrollArea::vertical().show(ui, |ui| match self.tab {
                    HostTab::Session => self.session_ui(ui, snapshot),
                    HostTab::Connected => self.connected_ui(ui, snapshot),
                    HostTab::Slots => self.slots_ui(ui, snapshot),
                    HostTab::Settings => self.settings_ui(ui, snapshot),
                    HostTab::Telemetry => self.telemetry_ui(ui),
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
            });
            ui.add_space(10.0);

            info_row(ui, "Listen address", &snapshot.listen_addr);
            info_row(ui, "Host name", &snapshot.host_name);
            info_row(ui, "Clients", &snapshot.clients.len().to_string());
            if snapshot.inputs_paused {
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Remote inputs are paused.")
                        .size(12.0)
                        .color(norte::WARNING),
                );
            }
        });

        self.qr_card(ui, snapshot);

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
            });
            ui.add_space(10.0);
            if snapshot.media_active {
                info_row(ui, "Video", "1920 × 1080, 60 fps, H.264");
                info_row(ui, "Audio", "Opus 48 kHz stereo");
                info_row(ui, "Bitrate", &format_bitrate(snapshot.media_bitrate_bps));
                info_row(
                    ui,
                    "Client feedback",
                    &format!(
                        "{} fps, {}% loss, {} ms RTT",
                        snapshot.media_decoded_fps,
                        snapshot.media_loss_permille as f32 / 10.0,
                        snapshot.media_rtt_ms
                    ),
                );
            } else {
                info_row(ui, "Stream", "No client is receiving media");
            }
        });
    }

    fn qr_card(&mut self, ui: &mut egui::Ui, snapshot: &ServerUiState) {
        let addresses = qr::local_ipv4_addresses();
        let selected = self
            .qr_address
            .clone()
            .filter(|ip| addresses.iter().any(|a| &a.ip == ip))
            .or_else(|| addresses.first().map(|a| a.ip.clone()));
        if let Some(ip) = selected.as_deref() {
            let payload = qr::payload(
                ip,
                self.config.listen_port,
                &snapshot.host_id,
                &snapshot.host_name,
            );
            let stale = self
                .qr_texture
                .as_ref()
                .map(|(cached, _)| cached != &payload)
                .unwrap_or(true);
            if stale {
                self.qr_texture = qr::texture(ui.ctx(), &payload).map(|texture| (payload, texture));
            }
        } else {
            self.qr_texture = None;
        }
        let mut chosen = selected.clone();
        card(ui, |ui| {
            ui.label(RichText::new("Connect from Android").size(18.0).strong());
            ui.add_space(4.0);
            ui.label(
                RichText::new("Scan this QR code in the r2p Android app to connect and pair.")
                    .size(12.0)
                    .color(norte::TEXT_MUTED),
            );
            ui.add_space(10.0);
            if addresses.is_empty() {
                ui.label(
                    RichText::new("No IPv4 network address available.")
                        .size(13.0)
                        .color(norte::TEXT_MUTED),
                );
                return;
            }
            if addresses.len() > 1 {
                let selected_label = chosen
                    .as_deref()
                    .and_then(|ip| addresses.iter().find(|a| a.ip == ip))
                    .map(|a| format!("{}  {}", a.name, a.ip))
                    .unwrap_or_default();
                egui::ComboBox::from_id_salt("qr-address")
                    .selected_text(selected_label)
                    .width(280.0)
                    .show_ui(ui, |ui| {
                        for option in &addresses {
                            let label = format!("{}  {}", option.name, option.ip);
                            let is_selected = chosen.as_deref() == Some(option.ip.as_str());
                            if ui.selectable_label(is_selected, label).clicked() {
                                chosen = Some(option.ip.clone());
                            }
                        }
                    });
                ui.add_space(8.0);
            } else if let Some(option) = addresses.first() {
                ui.label(
                    RichText::new(format!("{}  {}", option.name, option.ip))
                        .size(12.0)
                        .color(norte::TEXT_MUTED),
                );
                ui.add_space(8.0);
            }
            ui.horizontal(|ui| {
                if let Some((_, texture)) = &self.qr_texture {
                    ui.add(egui::Image::new(egui::load::SizedTexture::new(
                        texture.id(),
                        Vec2::splat(200.0),
                    )));
                } else {
                    ui.allocate_space(Vec2::splat(200.0));
                }
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    if let Some(ip) = &chosen {
                        ui.label(RichText::new("Address").size(12.0).color(norte::TEXT_MUTED));
                        ui.label(
                            RichText::new(format!("{}:{}", ip, self.config.listen_port))
                                .size(14.0)
                                .monospace(),
                        );
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Select the interface the phone can reach. Use the VPN/mesh interface for remote connections.")
                            .size(11.0)
                            .color(norte::TEXT_MUTED),
                    );
                });
            });
        });
        if chosen != selected {
            self.qr_address = chosen;
        }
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
                        RichText::new("Remote inputs are paused.")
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
                        RichText::new(format!("{} ({})", pending.device_name, pending.platform))
                            .size(13.0),
                    );
                    ui.label(
                        RichText::new(&pending.address)
                            .size(12.0)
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
                                RichText::new("Enter this PIN on the device to approve pairing.")
                                    .size(13.0),
                            );
                        });
                    });
                    ui.add_space(12.0);
                    if styled_button(ui, "Reject request", 14.0, ButtonPalette::danger(), None)
                        .clicked()
                    {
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
                    RichText::new("No trusted devices yet.")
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
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(&device.display_name).size(15.0).strong(),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{}   {}",
                                            device.platform,
                                            permissions_summary(device.permissions)
                                        ))
                                        .size(12.0)
                                        .color(norte::TEXT_MUTED),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if styled_button(ui, "Revoke", 14.0, ButtonPalette::danger(), None)
                                        .clicked()
                                    {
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
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&client.display_name).size(15.0).strong());
                            if client.muted {
                                badge(ui, "Muted", norte::WARNING);
                            }
                            if inputs_paused {
                                badge(ui, "Paused", norte::WARNING);
                            }
                            if client.input_mode == InputMode::Gamepad {
                                badge(ui, "Gamepad mode", norte::INFO);
                            }
                        });
                        ui.label(
                            RichText::new(&client.address)
                                .size(12.0)
                                .monospace()
                                .color(norte::TEXT_MUTED),
                        );
                        let mut status =
                            format!("Connected {}", format_duration(client.connected_secs));
                        if client.last_seen_secs_ago > 5 {
                            status.push_str(&format!(
                                "   Last seen {}s ago",
                                client.last_seen_secs_ago
                            ));
                        }
                        if client.held_input_count > 0 {
                            status.push_str(&format!("   {} inputs held", client.held_input_count));
                        }
                        ui.label(RichText::new(status).size(12.0).color(norte::TEXT_MUTED));
                    });
                });

                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    if permission_button(ui, "Gamepad", client.permissions.gamepad).clicked() {
                        self.server.send(HostCommand::SetPermission {
                            client_id: client.client_id.clone(),
                            kind: PermissionKind::Gamepad,
                            allowed: !client.permissions.gamepad,
                        });
                    }
                    if permission_button(ui, "Mouse", client.permissions.mouse).clicked() {
                        self.server.send(HostCommand::SetPermission {
                            client_id: client.client_id.clone(),
                            kind: PermissionKind::Mouse,
                            allowed: !client.permissions.mouse,
                        });
                    }
                    if permission_button(ui, "Keyboard", client.permissions.keyboard).clicked() {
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
                            "Slot: none available".to_owned()
                        } else {
                            format!("Slot: P{}", client.permissions.gamepad_slot)
                        };
                        ui.label(
                            RichText::new(slot_label)
                                .size(12.0)
                                .color(norte::TEXT_MUTED),
                        );
                        for slot in 1..=MAX_GAMEPAD_SLOTS {
                            let reserved = snapshot.gamepad.physical_mask & (1 << (slot - 1)) != 0;
                            let active = client.permissions.gamepad_slot == slot;
                            let response = slot_button(ui, &format!("P{slot}"), active, !reserved);
                            let response = if reserved {
                                response.on_disabled_hover_text("Reserved by a physical controller")
                            } else {
                                response
                            };
                            if response.clicked() && !active {
                                self.server.send(HostCommand::SetGamepadSlot {
                                    client_id: client.client_id.clone(),
                                    slot,
                                });
                            }
                        }
                    });
                    ui.label(
                        RichText::new("Selecting an occupied slot swaps clients.")
                            .size(11.0)
                            .color(norte::TEXT_MUTED),
                    );
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let mute_label = if client.muted { "Unmute" } else { "Mute" };
                    if styled_button(ui, mute_label, 13.0, ButtonPalette::neutral(), None).clicked()
                    {
                        self.server.send(HostCommand::SetMuted {
                            client_id: client.client_id.clone(),
                            muted: !client.muted,
                        });
                    }
                    if styled_button(ui, "Disconnect", 13.0, ButtonPalette::danger(), None)
                        .clicked()
                    {
                        self.server.send(HostCommand::Kick {
                            client_id: client.client_id.clone(),
                        });
                    }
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

        let starting = snapshot
            .clients
            .iter()
            .any(|client| client.permissions.gamepad && client.input_mode == InputMode::Gamepad);
        let (status_color, status_label) = if snapshot.gamepad.installing_service {
            (norte::INFO, "Installing gamepad service")
        } else if snapshot.gamepad.error.is_some() {
            (norte::DANGER, "Gamepad backend failed")
        } else if snapshot.gamepad.service_mode {
            (norte::SUCCESS, "Gamepad service running")
        } else if snapshot.gamepad.helper_running {
            (norte::WARNING, "On-demand helper running")
        } else if starting {
            (norte::INFO, "Starting helper. Approve the UAC prompt.")
        } else {
            (norte::TEXT_MUTED, "Gamepad backend not running")
        };
        if let Some(error) = &snapshot.gamepad.error {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(0xF2, 0x6E, 0x6E, 24))
                .stroke(Stroke::new(1.0, norte::DANGER))
                .corner_radius(8)
                .inner_margin(14)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Gamepad backend error")
                            .size(13.0)
                            .strong()
                            .color(norte::DANGER),
                    );
                    ui.label(RichText::new(error).size(12.0).color(norte::TEXT_MUTED));
                });
            ui.add_space(12.0);
        }

        card(ui, |ui| {
            ui.horizontal(|ui| {
                let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                ui.painter()
                    .circle_filled(dot_rect.center(), 5.0, status_color);
                ui.label(RichText::new(status_label).size(18.0).strong());
            });
            ui.add_space(10.0);
            info_row(
                ui,
                "Backend",
                if snapshot.gamepad.service_mode {
                    "Gamepad service"
                } else if snapshot.gamepad.helper_running {
                    "On-demand helper"
                } else {
                    "Not running"
                },
            );
            info_row(ui, "Driver", "HIDMaestro (Xbox 360 Controller)");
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
            info_row(ui, "Virtual controllers", &active);
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if !snapshot.gamepad.service_mode && !snapshot.gamepad.installing_service {
                    if styled_button(
                        ui,
                        "Install gamepad service",
                        13.0,
                        ButtonPalette::slot_active(),
                        None,
                    )
                    .clicked()
                    {
                        self.server.send(HostCommand::InstallGamepadService);
                    }
                }
                if snapshot.gamepad.helper_running || snapshot.gamepad.error.is_some() {
                    let label = if snapshot.gamepad.service_mode {
                        "Restart service connection"
                    } else if snapshot.gamepad.helper_running {
                        "Restart helper"
                    } else {
                        "Retry helper"
                    };
                    if styled_button(ui, label, 13.0, ButtonPalette::neutral(), None).clicked() {
                        self.server.send(HostCommand::RestartGamepadHelper);
                    }
                }
            });
            if snapshot.gamepad.installing_service {
                ui.label(
                    RichText::new(
                        "Approve the administrator prompt on this PC to install the service.",
                    )
                    .size(11.0)
                    .color(norte::TEXT_MUTED),
                );
            } else if snapshot.gamepad.service_mode {
                ui.label(
                    RichText::new(
                        "Background service active. Gamepad mode starts without UAC prompts.",
                    )
                    .size(11.0)
                    .color(norte::TEXT_MUTED),
                );
            } else {
                ui.label(
                    RichText::new(
                        "Install the background service once to avoid UAC prompts when gamepad mode starts.",
                    )
                    .size(11.0)
                    .color(norte::TEXT_MUTED),
                );
            }
        });

        ui.add_space(16.0);

        let waiting: Vec<&ClientView> = snapshot
            .clients
            .iter()
            .filter(|client| client.permissions.gamepad && client.permissions.gamepad_slot == 0)
            .collect();
        if !waiting.is_empty() {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(0xF2, 0xC9, 0x4C, 24))
                .stroke(Stroke::new(1.0, norte::WARNING))
                .corner_radius(8)
                .inner_margin(14)
                .show(ui, |ui| {
                    ui.label(RichText::new("No free slot").size(15.0).strong());
                    for client in &waiting {
                        ui.label(
                            RichText::new(&client.display_name)
                                .size(13.0)
                                .color(norte::TEXT_MUTED),
                        );
                    }
                    ui.label(
                        RichText::new(
                            "Disconnect a client or remove gamepad access to free a slot.",
                        )
                        .size(12.0)
                        .color(norte::TEXT_MUTED),
                    );
                });
            ui.add_space(12.0);
        }

        let has_gamepad_clients = snapshot
            .clients
            .iter()
            .any(|client| client.permissions.gamepad);
        if !has_gamepad_clients {
            card(ui, |ui| {
                ui.label(
                    RichText::new(
                        "No clients have gamepad access. Grant Gamepad permission in Connected.",
                    )
                    .size(13.0)
                    .color(norte::TEXT_MUTED),
                );
            });
            ui.add_space(12.0);
        }

        for slot in 1..=MAX_GAMEPAD_SLOTS {
            let reserved = snapshot.gamepad.physical_mask & (1 << (slot - 1)) != 0;
            let owner = snapshot.clients.iter().find(|client| {
                client.permissions.gamepad && client.permissions.gamepad_slot == slot
            });
            Frame::new()
                .fill(norte::SURFACE_OVERLAY)
                .stroke(Stroke::new(1.0, norte::BORDER_STRONG))
                .corner_radius(8)
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    let slot_color = if reserved {
                        norte::WARNING
                    } else if owner.is_some() {
                        if snapshot.gamepad.controllers.contains(&slot) {
                            norte::ACCENT
                        } else {
                            norte::INFO
                        }
                    } else {
                        norte::TEXT_MUTED
                    };
                    ui.horizontal(|ui| {
                        badge(ui, &format!("P{slot}"), slot_color);
                        if reserved {
                            ui.label(RichText::new("Physical controller").size(15.0).strong());
                        } else if let Some(client) = owner {
                            ui.label(RichText::new(&client.display_name).size(15.0).strong());
                            if client.input_mode == InputMode::Gamepad {
                                badge(ui, "Gamepad mode", norte::INFO);
                            }
                            if client.muted {
                                badge(ui, "Muted", norte::WARNING);
                            }
                            let status = if snapshot.gamepad.controllers.contains(&slot) {
                                "Ready"
                            } else if client.input_mode == InputMode::Gamepad {
                                "Starting helper"
                            } else {
                                "Waiting for gamepad mode"
                            };
                            ui.label(RichText::new(status).size(12.0).color(norte::TEXT_MUTED));
                        } else {
                            ui.label(RichText::new("Free").size(15.0).strong());
                        }
                    });
                    if let Some(client) = owner {
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            let mute_label = if client.muted { "Unmute" } else { "Mute" };
                            if styled_button(ui, mute_label, 12.0, ButtonPalette::neutral(), None)
                                .clicked()
                            {
                                self.server.send(HostCommand::SetMuted {
                                    client_id: client.client_id.clone(),
                                    muted: !client.muted,
                                });
                            }
                            if styled_button(
                                ui,
                                "Remove gamepad access",
                                12.0,
                                ButtonPalette::neutral(),
                                None,
                            )
                            .clicked()
                            {
                                self.server.send(HostCommand::SetPermission {
                                    client_id: client.client_id.clone(),
                                    kind: PermissionKind::Gamepad,
                                    allowed: false,
                                });
                            }
                            if styled_button(ui, "Disconnect", 12.0, ButtonPalette::danger(), None)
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
                                RichText::new("Reassign:")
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
                                let response = if target_reserved {
                                    response
                                        .on_disabled_hover_text("Reserved by a physical controller")
                                } else {
                                    response
                                };
                                if response.clicked() && !active {
                                    self.server.send(HostCommand::SetGamepadSlot {
                                        client_id: client.client_id.clone(),
                                        slot: target,
                                    });
                                }
                            }
                        });
                        ui.label(
                            RichText::new("Selecting an occupied slot swaps clients.")
                                .size(11.0)
                                .color(norte::TEXT_MUTED),
                        );
                    }
                });
            ui.add_space(6.0);
        }
    }

    fn telemetry_ui(&self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            ui.label(
                RichText::new("Telemetry is not available yet.")
                    .size(13.0)
                    .color(norte::TEXT_MUTED),
            );
        });
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui, snapshot: &ServerUiState) {
        card(ui, |ui| {
            ui.label(RichText::new("Host identity").size(18.0).strong());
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
            ui.label(RichText::new("About").size(18.0).strong());
            ui.add_space(10.0);
            let rows = [
                (
                    "Host ID",
                    snapshot.host_id.chars().take(8).collect::<String>(),
                ),
                ("Host version", r2p_core::HOST_VERSION.to_owned()),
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
        self.side_panel(ui, &snapshot);
        self.central_panel(ui, &snapshot);
    }
}

fn card(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    Frame::new()
        .fill(norte::SURFACE)
        .stroke(Stroke::new(1.0, norte::BORDER))
        .corner_radius(10)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add_contents(ui);
        });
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
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.5).strong().color(color));
        });
}

fn info_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [150.0, 18.0],
            egui::Label::new(
                RichText::new(format!("{label}:"))
                    .size(13.0)
                    .color(norte::TEXT_MUTED),
            ),
        );
        ui.label(RichText::new(value).size(13.0).monospace());
    });
}

#[derive(Clone, Copy)]
struct ButtonPalette {
    fill: Color32,
    hover_fill: Color32,
    active_fill: Color32,
    stroke: Color32,
    hover_stroke: Color32,
    active_stroke: Color32,
    text: Color32,
    hover_text: Color32,
    active_text: Color32,
}

impl ButtonPalette {
    fn neutral() -> Self {
        Self {
            fill: norte::SURFACE_RAISED,
            hover_fill: norte::SURFACE_HOVER,
            active_fill: norte::SURFACE_HOVER,
            stroke: norte::BORDER_STRONG,
            hover_stroke: norte::ACCENT,
            active_stroke: norte::ACCENT,
            text: norte::TEXT,
            hover_text: norte::TEXT,
            active_text: norte::TEXT,
        }
    }

    fn danger() -> Self {
        Self {
            fill: norte::SURFACE_RAISED,
            hover_fill: Color32::from_rgb(0x3D, 0x24, 0x28),
            active_fill: Color32::from_rgb(0x4A, 0x29, 0x2E),
            stroke: norte::DANGER,
            hover_stroke: norte::DANGER,
            active_stroke: norte::DANGER,
            text: norte::DANGER,
            hover_text: norte::DANGER,
            active_text: norte::DANGER,
        }
    }

    fn success() -> Self {
        Self {
            fill: norte::SUCCESS,
            hover_fill: Color32::from_rgb(0x7A, 0xE5, 0x9F),
            active_fill: Color32::from_rgb(0x4F, 0xC2, 0x79),
            stroke: norte::SUCCESS,
            hover_stroke: Color32::from_rgb(0x9A, 0xF0, 0xB8),
            active_stroke: norte::SUCCESS,
            text: norte::ACCENT_CONTRAST,
            hover_text: norte::ACCENT_CONTRAST,
            active_text: norte::ACCENT_CONTRAST,
        }
    }

    fn slot_active() -> Self {
        Self {
            fill: norte::ACCENT,
            hover_fill: norte::ACCENT_HOVER,
            active_fill: norte::ACCENT_STRONG,
            stroke: norte::ACCENT,
            hover_stroke: norte::ACCENT_HOVER,
            active_stroke: norte::ACCENT_STRONG,
            text: norte::ACCENT_CONTRAST,
            hover_text: norte::ACCENT_CONTRAST,
            active_text: norte::ACCENT_CONTRAST,
        }
    }

    fn slot_disabled() -> Self {
        Self {
            fill: norte::SURFACE,
            hover_fill: norte::SURFACE,
            active_fill: norte::SURFACE,
            stroke: norte::BORDER,
            hover_stroke: norte::BORDER,
            active_stroke: norte::BORDER,
            text: norte::TEXT_MUTED,
            hover_text: norte::TEXT_MUTED,
            active_text: norte::TEXT_MUTED,
        }
    }

    fn permission_active() -> Self {
        Self {
            fill: Color32::from_rgba_unmultiplied(0x62, 0xD9, 0x8B, 36),
            hover_fill: Color32::from_rgba_unmultiplied(0x62, 0xD9, 0x8B, 64),
            active_fill: Color32::from_rgba_unmultiplied(0x62, 0xD9, 0x8B, 84),
            stroke: norte::SUCCESS,
            hover_stroke: norte::SUCCESS,
            active_stroke: norte::SUCCESS,
            text: norte::SUCCESS,
            hover_text: norte::SUCCESS,
            active_text: norte::SUCCESS,
        }
    }

    fn permission_inactive() -> Self {
        Self {
            fill: norte::SURFACE_RAISED,
            hover_fill: norte::SURFACE_HOVER,
            active_fill: norte::SURFACE_HOVER,
            stroke: norte::BORDER_STRONG,
            hover_stroke: norte::ACCENT,
            active_stroke: norte::ACCENT,
            text: norte::TEXT_MUTED,
            hover_text: norte::TEXT,
            active_text: norte::TEXT,
        }
    }

    fn sidebar(selected: bool) -> Self {
        if selected {
            Self {
                fill: Color32::from_rgba_unmultiplied(0x47, 0x9E, 0xF5, 32),
                hover_fill: Color32::from_rgba_unmultiplied(0x47, 0x9E, 0xF5, 56),
                active_fill: Color32::from_rgba_unmultiplied(0x47, 0x9E, 0xF5, 72),
                stroke: norte::ACCENT,
                hover_stroke: norte::ACCENT,
                active_stroke: norte::ACCENT,
                text: norte::TEXT,
                hover_text: norte::TEXT,
                active_text: norte::TEXT,
            }
        } else {
            Self {
                fill: Color32::TRANSPARENT,
                hover_fill: norte::SURFACE_HOVER,
                active_fill: norte::SURFACE_HOVER,
                stroke: Color32::TRANSPARENT,
                hover_stroke: norte::BORDER_STRONG,
                active_stroke: norte::ACCENT,
                text: norte::TEXT_MUTED,
                hover_text: norte::TEXT,
                active_text: norte::TEXT,
            }
        }
    }
}

fn apply_button_palette(ui: &mut egui::Ui, palette: ButtonPalette) {
    let widgets = &mut ui.visuals_mut().widgets;
    widgets.noninteractive.bg_fill = palette.fill;
    widgets.noninteractive.weak_bg_fill = palette.fill;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.stroke);
    widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text);
    widgets.inactive.bg_fill = palette.fill;
    widgets.inactive.weak_bg_fill = palette.fill;
    widgets.inactive.bg_stroke = Stroke::new(1.0, palette.stroke);
    widgets.inactive.fg_stroke = Stroke::new(1.0, palette.text);
    widgets.hovered.bg_fill = palette.hover_fill;
    widgets.hovered.weak_bg_fill = palette.hover_fill;
    widgets.hovered.bg_stroke = Stroke::new(1.0, palette.hover_stroke);
    widgets.hovered.fg_stroke = Stroke::new(1.5, palette.hover_text);
    widgets.active.bg_fill = palette.active_fill;
    widgets.active.weak_bg_fill = palette.active_fill;
    widgets.active.bg_stroke = Stroke::new(1.0, palette.active_stroke);
    widgets.active.fg_stroke = Stroke::new(1.0, palette.active_text);
}

fn styled_button(
    ui: &mut egui::Ui,
    label: &str,
    size: f32,
    palette: ButtonPalette,
    min_size: Option<Vec2>,
) -> egui::Response {
    ui.scope(|ui| {
        apply_button_palette(ui, palette);
        let mut button = egui::Button::new(RichText::new(label).size(size)).corner_radius(6);
        if let Some(min_size) = min_size {
            button = button.min_size(min_size);
        }
        ui.add(button)
    })
    .inner
}

fn permission_button(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let palette = if active {
        ButtonPalette::permission_active()
    } else {
        ButtonPalette::permission_inactive()
    };
    styled_button(ui, label, 13.0, palette, None)
}

fn slot_button(ui: &mut egui::Ui, label: &str, active: bool, enabled: bool) -> egui::Response {
    let palette = if active {
        ButtonPalette::slot_active()
    } else if enabled {
        ButtonPalette::neutral()
    } else {
        ButtonPalette::slot_disabled()
    };
    ui.scope(|ui| {
        apply_button_palette(ui, palette);
        ui.add_enabled(
            enabled || active,
            egui::Button::new(RichText::new(label).size(12.0)).corner_radius(6),
        )
    })
    .inner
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
