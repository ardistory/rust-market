//! Windows system tray icon and menu for background monitoring.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use cpui::Waker;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

const OPEN_ID: &str = "rust-market-open";
const QUIT_ID: &str = "rust-market-quit";

static WAKER: Mutex<Option<Waker>> = Mutex::new(None);
static ACTIONS: Mutex<Vec<Action>> = Mutex::new(Vec::new());
static HANDLERS_SET: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Open,
    Quit,
}

pub struct DesktopTray {
    _icon: TrayIcon,
}

fn push(action: Action) {
    ACTIONS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(action);
    if let Some(waker) = WAKER.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        waker.wake();
    }
}

fn install_handlers() {
    if HANDLERS_SET.swap(true, Ordering::Relaxed) {
        return;
    }
    MenuEvent::set_event_handler(Some(|event: MenuEvent| {
        match event.id.0.as_str() {
            OPEN_ID => push(Action::Open),
            QUIT_ID => push(Action::Quit),
            _ => {}
        }
    }));
    TrayIconEvent::set_event_handler(Some(|event: TrayIconEvent| match event {
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        }
        | TrayIconEvent::DoubleClick {
            button: MouseButton::Left,
            ..
        } => push(Action::Open),
        _ => {}
    }));
}

impl DesktopTray {
    pub fn install(waker: &Waker) -> Option<Self> {
        Self::update_waker(waker);
        install_handlers();

        let menu = Menu::new();
        let open = MenuItem::with_id(OPEN_ID, "Open Rust Market", true, None);
        let separator = PredefinedMenuItem::separator();
        let quit = MenuItem::with_id(QUIT_ID, "Quit Rust Market", true, None);
        menu.append_items(&[&open, &separator, &quit]).ok()?;

        let icon = tray_icon::Icon::from_rgba(
            include_bytes!("../assets/tray-icon-32.rgba").to_vec(),
            32,
            32,
        )
        .ok()?;

        TrayIconBuilder::new()
            .with_tooltip("Rust Market")
            .with_icon(icon)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .ok()
            .map(|icon| Self { _icon: icon })
    }

    pub fn update_waker(waker: &Waker) {
        *WAKER.lock().unwrap_or_else(|e| e.into_inner()) = Some(waker.clone());
    }

    pub fn drain() -> Vec<Action> {
        std::mem::take(&mut *ACTIONS.lock().unwrap_or_else(|e| e.into_inner()))
    }
}
