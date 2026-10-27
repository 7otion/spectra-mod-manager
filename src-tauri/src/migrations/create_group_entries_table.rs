use tauri_plugin_7otion_sqlite::migrate::{Migration, Schema};

pub struct CreateGroupEntriesTable;

impl Migration for CreateGroupEntriesTable {
    const NAME: &'static str = "create_group_entries_table";

    fn up(schema: &mut Schema) {
        schema.create("group_entries", |table| {
            table.id();
            table.integer("group_id").references("groups");
            table.text("position");
            table.boolean("collapsed").default(false);
            table.integer("mod_id").nullable().references("mods");
            table
                .integer("separator_id")
                .nullable()
                .unique()
                .references("separators");
            table.unique(&["group_id", "position"]);
            table.unique(&["group_id", "mod_id"]);
        });
    }
}
