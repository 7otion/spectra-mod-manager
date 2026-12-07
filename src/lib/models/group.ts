import { Column, Model } from '@7otion-tauri/orm';

import { Game } from './game';
import { Tag, type TagColor } from './tag';

export class Group extends Model<typeof Group.schema> {
	static readonly schema = this.define({
		table: 'groups',
		columns: {
			id: Column.integer().primary().generated(),
			game_id: Column.integer(),
			name: Column.text(),
			color: Column.text<TagColor>().nullable(),
			position: Column.text(),
			steam_collection_id: Column.text().nullable(),
		},
	});

	static readonly mutators = this.mutate({
		color: (value) => Tag.checkColor(value),
	});

	static readonly relations = {
		game: this.belongsTo(() => Game, {
			foreignKey: 'game_id',
			onDelete: 'restrict',
		}),
	};
}
