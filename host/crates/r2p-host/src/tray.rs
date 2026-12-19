use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use eframe::egui;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Open,
    Quit,
}

/// System tray icon and its menu actions.
pub struct Tray {
    _icon: TrayIcon,
    actions: Arc<Mutex<VecDeque<TrayAction>>>,
}

impl Tray {
    pub fn new(icon: Icon, ctx: &egui::Context) -> Result<Self, String> {
        let menu = Menu::new();
        let open_item = MenuItem::with_id("r2p-open", "Open r2p Host", true, None);
        let quit_item = MenuItem::with_id("r2p-quit", "Quit", true, None);

        menu.append(&open_item).map_err(|err| err.to_string())?;
        menu.append(&PredefinedMenuItem::separator())
            .map_err(|err| err.to_string())?;
        menu.append(&quit_item).map_err(|err| err.to_string())?;

        let open_id = open_item.id().clone();
        let quit_id = quit_item.id().clone();

        let tray_icon = TrayIconBuilder::new()
            .with_tooltip("r2p Host")
            .with_icon(icon)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(true)
            .build()
            .map_err(|err| err.to_string())?;

        let actions: Arc<Mutex<VecDeque<TrayAction>>> = Arc::new(Mutex::new(VecDeque::new()));
        let handler_actions = Arc::clone(&actions);
        let repaint_ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            let action = if event.id == open_id {
                Some(TrayAction::Open)
            } else if event.id == quit_id {
                Some(TrayAction::Quit)
            } else {
                None
            };

            if let Some(action) = action {
                if let Ok(mut queue) = handler_actions.lock() {
                    queue.push_back(action);
                }
                repaint_ctx.request_repaint();
            }
        })));

        Ok(Self {
            _icon: tray_icon,
            actions,
        })
    }

    pub fn poll(&self) -> Vec<TrayAction> {
        let Ok(mut queue) = self.actions.lock() else {
            return Vec::new();
        };
        queue.drain(..).collect()
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        MenuEvent::set_event_handler(None);
    }
}
