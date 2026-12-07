import { Column, Model } from '@7otion-tauri/orm';

import { Mod } from './mod';

export class ModGameFile extends Model<typeof ModGameFile.schema> {
	static readonly schema = this.define({
		table: 'mod_game_files',
		columns: {
			id: Column.integer().primary().generated(),
			mod_id: Column.integer(),
			name: Column.text(),
		},
	});

	static readonly relations = {
		mod: this.belongsTo(() => Mod, {
			foreignKey: 'mod_id',
			onDelete: 'cascade',
		}),
	};
}
