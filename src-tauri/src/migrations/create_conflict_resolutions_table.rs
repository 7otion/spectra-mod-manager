use tauri_plugin_7otion_sqlite::migrate::{Migration, Schema};

pub struct CreateConflictResolutionsTable;

impl Migration for CreateConflictResolutionsTable {
    const NAME: &'static str = "create_conflict_resolutions_table";

    fn up(schema: &mut Schema) {
        schema.create("conflict_resolutions", |table| {
            table.id();
            table.text("kind");
            table.integer("winner_mod_id").references("mods");
            table.integer("loser_mod_id").references("mods");
            table.text("item");
            table.text("fingerprint");
            table.unique(&["kind", "winner_mod_id", "loser_mod_id", "item"]);
        });
    }
}
