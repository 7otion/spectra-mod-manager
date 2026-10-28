#[tauri::command(rename_all = "snake_case")]
pub fn log_frontend_error(message: String) {
    tracing::error!(target: "frontend", "{message}");
}
