use tauri_plugin_7otion_sqlite::migrate::{Migration, Schema};

pub struct CreateNoticeIgnoresTable;

impl Migration for CreateNoticeIgnoresTable {
    const NAME: &'static str = "create_notice_ignores_table";

    fn up(schema: &mut Schema) {
        schema.create("notice_ignores", |table| {
            table.id();
            table.integer("game_id").references("games");
            table.text("key");
            table.unique(&["game_id", "key"]);
        });
    }
}
