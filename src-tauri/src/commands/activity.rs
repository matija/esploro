use crate::{
    mcp::activity::{Activity, ActivityStore},
    AppError,
};
use std::sync::Arc;
use tauri::{Emitter, State};

pub(crate) fn emit_history<R: tauri::Runtime>(app: &tauri::AppHandle<R>, store: &ActivityStore) {
    let _ = app.emit("mcp-activity-changed", store.history());
}

#[tauri::command]
#[specta::specta]
pub fn get_mcp_history(store: State<'_, Arc<ActivityStore>>) -> Vec<Activity> {
    store.history()
}

#[tauri::command]
#[specta::specta]
pub fn clear_mcp_history(
    app: tauri::AppHandle,
    store: State<'_, Arc<ActivityStore>>,
) -> Result<(), AppError> {
    store.clear()?;
    emit_history(&app, &store);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn get_mcp_history_degraded(store: State<'_, Arc<ActivityStore>>) -> bool {
    store.degraded()
}

#[tauri::command]
#[specta::specta]
pub fn retry_mcp_history(store: State<'_, Arc<ActivityStore>>) -> Result<(), AppError> {
    store.retry()
}
