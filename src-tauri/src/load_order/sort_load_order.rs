use super::SortItem;
use crate::error::AppError;
use crate::games;

#[tauri::command(rename_all = "snake_case")]
pub async fn sort_load_order(app_id: u32, items: Vec<SortItem>) -> Result<Vec<String>, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        let game = games::find(app_id)?;
        Ok(game
            .sort_order(&items)
            .into_iter()
            .map(|item| item.id)
            .collect())
    })
    .await?
}
