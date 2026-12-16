use tauri::{AppHandle, Emitter, Runtime};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::config::HotkeyConfig;
use crate::window::show_main;

/// 只把 toggleFocus / togglePin 注册为系统级全局快捷键。
/// selectPrev / selectNext 由前端在窗口聚焦时处理，避免劫持 Alt+↑/↓。
pub fn register_global_hotkeys<R: Runtime>(
    app: &AppHandle<R>,
    hotkeys: &HotkeyConfig,
) -> Vec<String> {
    let mut warnings = Vec::new();
    if let Err(error) = app.global_shortcut().unregister_all() {
        warnings.push(format!("清除旧快捷键失败：{error}"));
    }

    let entries = [
        (
            "聚焦快捷键",
            hotkeys.toggle_focus.as_str(),
            "hotkey://toggle-focus",
        ),
        (
            "置顶快捷键",
            hotkeys.toggle_pin.as_str(),
            "hotkey://toggle-pin",
        ),
    ];

    for (label, accelerator, event_name) in entries {
        let result = app.global_shortcut().on_shortcut(
            accelerator,
            move |app, _shortcut, shortcut_event| {
                if shortcut_event.state == ShortcutState::Pressed {
                    show_main(app);
                    if let Err(error) = app.emit(event_name, ()) {
                        log::warn!("推送 {event_name} 失败：{error}");
                    }
                }
            },
        );
        if let Err(error) = result {
            warnings.push(format!("{label}「{accelerator}」注册失败：{error}"));
        }
    }

    warnings
}
