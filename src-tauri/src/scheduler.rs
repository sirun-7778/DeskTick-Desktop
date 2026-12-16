use std::sync::Arc;
use std::time::Duration;

use tauri::AppHandle;

use crate::state::Runtime;
use crate::{calendar_sync, todo_sync, weather_service};

/// 后台调度：启动后稍等界面就绪，再按各源周期刷新日历与天气。
pub fn spawn(app: AppHandle, runtime: Arc<Runtime>) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(2)).await;
        run_once(&app, &runtime).await;

        let mut interval = tokio::time::interval(Duration::from_secs(60));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            run_once(&app, &runtime).await;
        }
    });
}

async fn run_once(app: &AppHandle, runtime: &Arc<Runtime>) {
    if let Err(error) = calendar_sync::sync_due(app, runtime).await {
        log::warn!("日历调度同步失败：{error}");
    }
    if let Err(error) = weather_service::refresh(app, runtime, false).await {
        log::warn!("天气调度同步失败：{error}");
    }
    if let Err(error) = todo_sync::sync_due(app, runtime).await {
        log::warn!("待办自动同步失败：{error}");
    }
}
