import { Column, Model } from '@7otion-tauri/orm';

import { Game } from './game';
import { Profile } from './profile';

export class Launch extends Model<typeof Launch.schema> {
	static readonly schema = this.define({
		table: 'launches',
		columns: {
			id: Column.integer().primary().generated(),
			game_id: Column.integer(),
			profile_id: Column.integer().nullable(),
			profile_name: Column.text().nullable(),
			started_at: Column.date('unix'),
			ended_at: Column.date('unix').nullable(),
			loaded_save: Column.text().nullable(),
		},
	});

	static readonly relations = {
		game: this.belongsTo(() => Game, {
			foreignKey: 'game_id',
			onDelete: 'restrict',
		}),
		profile: this.belongsTo(() => Profile, {
			foreignKey: 'profile_id',
			onDelete: 'nullify',
		}),
	};
}
