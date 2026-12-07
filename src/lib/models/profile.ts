import { Column, Model } from '@7otion-tauri/orm';

import { Game } from './game';

export class Profile extends Model<typeof Profile.schema> {
	static readonly schema = this.define({
		table: 'profiles',
		columns: {
			id: Column.integer().primary().generated(),
			game_id: Column.integer(),
			name: Column.text(),
			position: Column.integer(),
			created_at: Column.date('unix'),
			last_used_at: Column.date('unix').nullable(),
		},
	});

	static readonly relations = {
		game: this.belongsTo(() => Game, {
			foreignKey: 'game_id',
			onDelete: 'restrict',
		}),
	};
}
