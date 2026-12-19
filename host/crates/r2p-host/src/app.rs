use std::time::{Duration, Instant};

use eframe::CreationContext;
use eframe::egui::{self, Align, Color32, Frame, Layout, RichText, ScrollArea, Stroke, Vec2};
use r2p_core::{ConfigStore, HostConfig};
use r2p_protocol::PROTOCOL_MAJOR;

use crate::brand;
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
            Self::Session => "M3",
            Self::Connected => "M2",
            Self::Slots => "M4",
            Self::Telemetry => "M2–M3",
            Self::Settings => "M1",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Session => "Remote desktop streaming and input arrive in M3.",
            Self::Connected => "Discovery, pairing and multi-client sessions arrive in M2.",
            Self::Slots => "Virtual XInput gamepads and slot assignment arrive in M4.",
            Self::Telemetry => {
                "Session metrics and latency telemetry arrive with sessions and streaming."
            }
            Self::Settings => "Host configuration is available now and persists locally.",
        }
    }

    fn planned(self) -> &'static [&'static str] {
        match self {
            Self::Session => &[
                "Primary display capture with H.264 video and system audio with Opus",
                "Trackpad, mouse, keyboard, shortcuts and media keys",
                "Immersive portrait session on the Android client",
            ],
            Self::Connected => &[
                "mDNS/DNS-SD host discovery with manual IP fallback",
                "Host-approved pairing with a six-digit PIN and trusted devices",
                "Per-client permissions, mute, pause inputs and disconnect",
            ],
            Self::Slots => &[
                "Up to four virtual XInput controllers, one per client",
                "Automatic slot assignment with manual host reassignment",
                "Touch layouts, layout editor and per-game profiles",
            ],
            Self::Telemetry => &[
                "Control RTT, packet loss and input queue depth",
                "Encode/decode FPS, bitrate and end-to-end latency",
                "Local structured logs and diagnostics export",
            ],
            Self::Settings => &[],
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

        Self {
            config,
            store,
            tab: HostTab::Session,
            tray,
            allow_close: false,
            config_error: None,
            last_saved: None,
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
                        RichText::new("Foundation shell · M1")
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

    fn central_panel(&mut self, root: &mut egui::Ui) {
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
                        badge(ui, "M1 · FOUNDATION", norte::ACCENT);
                    });
                });

                ui.add_space(20.0);

                ScrollArea::vertical().show(ui, |ui| {
                    if self.tab == HostTab::Settings {
                        self.settings_ui(ui);
                    } else {
                        self.placeholder_ui(ui);
                    }
                });
            });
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
                    "This screen is a placeholder in M1; no product feature is implemented yet.",
                )
                .size(12.0)
                .color(norte::TEXT_MUTED),
            );
        });
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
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
                    RichText::new("reserved for the M2 control channel")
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
        self.side_panel(ui);
        self.central_panel(ui);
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
