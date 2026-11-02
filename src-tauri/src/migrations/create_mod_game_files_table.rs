use tauri_plugin_7otion_sqlite::migrate::{Migration, Schema};

pub struct CreateModGameFilesTable;

impl Migration for CreateModGameFilesTable {
    const NAME: &'static str = "create_mod_game_files_table";

    fn up(schema: &mut Schema) {
        schema.create("mod_game_files", |table| {
            table.id();
            table.integer("mod_id").references("mods");
            table.text("name");
            table.unique(&["mod_id", "name"]);
            table.index(&["name"]);
        });
        schema.execute(
            "INSERT INTO mod_game_files (mod_id, name) \
             SELECT id, game_ref FROM mods WHERE game_ref IS NOT NULL",
        );
        schema.alter("mods", |table| {
            table.drop_index(&["game_id", "game_ref"]);
            table.drop("game_ref");
        });
    }
}
