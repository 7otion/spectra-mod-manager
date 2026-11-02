import { Column, Model } from '@7otion-tauri/orm';

export class ModGameFile extends Model<typeof ModGameFile.schema> {
	static readonly schema = this.define({
		table: 'mod_game_files',
		columns: {
			id: Column.integer().primary().generated(),
			mod_id: Column.integer(),
			name: Column.text(),
		},
	});
}
