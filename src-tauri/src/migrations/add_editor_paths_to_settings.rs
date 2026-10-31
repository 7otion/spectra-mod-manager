use tauri_plugin_7otion_sqlite::migrate::{Migration, Schema};

pub struct AddEditorPathsToSettings;

impl Migration for AddEditorPathsToSettings {
    const NAME: &'static str = "add_editor_paths_to_settings";

    fn up(schema: &mut Schema) {
        schema.alter("settings", |table| {
            table.json("editor_paths").nullable();
        });
    }
}
