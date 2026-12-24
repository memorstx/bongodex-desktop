//! The icon next to the clock and its menu.

use crate::{commands, show_window, text};
use bongodex_core::engine::Status;
use tauri::{
    menu::{Menu, MenuBuilder, MenuItemBuilder},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Wry,
};

const ID: &str = "main";

fn menu(app: &AppHandle, status: &Status) -> tauri::Result<Menu<Wry>> {
    MenuBuilder::new(app)
        .item(&MenuItemBuilder::new(text::activity(status.activity)).enabled(false).build(app)?)
        .separator()
        .text("settings", text::settings())
        .text("open", text::open_bongodex())
        .separator()
        .text("quit", text::quit())
        .build()
}

pub fn create(app: &AppHandle, status: &Status) -> tauri::Result<()> {
    TrayIconBuilder::with_id(ID)
        .icon(tauri::include_image!("icons/tray.png"))
        .tooltip(text::NAME)
        .menu(&menu(app, status)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "settings" => show_window(app),
            "open" => {
                let app = app.clone();
                std::thread::spawn(move || commands::open_page(app, "home"));
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

pub fn refresh(app: &AppHandle, status: &Status) {
    let Some(tray) = app.tray_by_id(ID) else { return };
    if let Ok(menu) = menu(app, status) {
        let _ = tray.set_menu(Some(menu));
    }
    let _ = tray.set_tooltip(Some(format!("{}: {}", text::NAME, text::activity(status.activity))));
}
