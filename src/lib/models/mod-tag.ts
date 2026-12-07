import { Column, Model } from '@7otion-tauri/orm';

import { Mod } from './mod';
import { Tag } from './tag';

export class ModTag extends Model<typeof ModTag.schema> {
	static readonly schema = this.define({
		table: 'mod_tags',
		columns: {
			mod_id: Column.integer().primary(),
			tag_id: Column.integer().primary(),
		},
	});

	static readonly relations = {
		mod: this.belongsTo(() => Mod, {
			foreignKey: 'mod_id',
			onDelete: 'cascade',
		}),
		tag: this.belongsTo(() => Tag, {
			foreignKey: 'tag_id',
			onDelete: 'cascade',
		}),
	};
}
