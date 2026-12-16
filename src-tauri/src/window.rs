use serde::Serialize;
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Runtime, WebviewWindow};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub index: usize,
    pub name: Option<String>,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub scale_factor: f64,
    pub is_primary: bool,
}

pub fn list_monitors<R: Runtime>(window: &WebviewWindow<R>) -> Result<Vec<MonitorInfo>, String> {
    let monitors = window
        .available_monitors()
        .map_err(|error| format!("枚举显示器失败：{error}"))?;
    let primary = window
        .primary_monitor()
        .map_err(|error| format!("读取主显示器失败：{error}"))?;
    let primary_key = primary.as_ref().map(|monitor| {
        (
            monitor.position().x,
            monitor.position().y,
            monitor.size().width,
            monitor.size().height,
        )
    });

    Ok(monitors
        .iter()
        .enumerate()
        .map(|(index, monitor)| {
            let key = (
                monitor.position().x,
                monitor.position().y,
                monitor.size().width,
                monitor.size().height,
            );
            MonitorInfo {
                index,
                name: monitor.name().map(|name| name.to_string()),
                width: monitor.size().width,
                height: monitor.size().height,
                x: monitor.position().x,
                y: monitor.position().y,
                scale_factor: monitor.scale_factor(),
                is_primary: primary_key == Some(key),
            }
        })
        .collect())
}

pub fn list_monitors_for_app<R: Runtime>(app: &AppHandle<R>) -> Result<Vec<MonitorInfo>, String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "主窗口不存在".to_string())?;
    list_monitors(&window)
}

pub fn show_main<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn apply_display_settings<R: Runtime>(
    app: &AppHandle<R>,
    target_monitor_index: Option<usize>,
    always_on_top: bool,
) -> Result<(), String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "主窗口不存在".to_string())?;
    window
        .set_always_on_top(always_on_top)
        .map_err(|error| format!("设置窗口置顶失败：{error}"))?;

    if let Some(index) = target_monitor_index {
        let monitors = window
            .available_monitors()
            .map_err(|error| format!("枚举显示器失败：{error}"))?;
        let monitor = monitors.get(index).ok_or_else(|| {
            format!(
                "目标显示器索引 {index} 不存在（仅检测到 {} 台显示器）",
                monitors.len()
            )
        })?;
        window
            .set_fullscreen(false)
            .map_err(|error| format!("退出全屏失败：{error}"))?;
        window
            .set_position(PhysicalPosition::new(monitor.position().x, monitor.position().y))
            .map_err(|error| format!("移动窗口到目标显示器失败：{error}"))?;
        window
            .set_size(PhysicalSize::new(monitor.size().width, monitor.size().height))
            .map_err(|error| format!("调整窗口尺寸失败：{error}"))?;
        window
            .set_fullscreen(true)
            .map_err(|error| format!("进入全屏失败：{error}"))?;
    } else if window.is_fullscreen().unwrap_or(false) {
        window
            .set_fullscreen(false)
            .map_err(|error| format!("退出全屏失败：{error}"))?;
        window
            .set_size(LogicalSize::new(1280.0, 480.0))
            .map_err(|error| format!("恢复窗口尺寸失败：{error}"))?;
        let _ = window.center();
    }
    Ok(())
}
