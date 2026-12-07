import { Column, Model } from '@7otion-tauri/orm';

import { Group } from './group';
import { Mod } from './mod';
import { Profile } from './profile';

export class ProfileGroupDisabled extends Model<
	typeof ProfileGroupDisabled.schema
> {
	static readonly schema = this.define({
		table: 'profile_group_disabled',
		columns: {
			profile_id: Column.integer().primary(),
			group_id: Column.integer().primary(),
			mod_id: Column.integer().primary(),
		},
	});

	static readonly relations = {
		profile: this.belongsTo(() => Profile, {
			foreignKey: 'profile_id',
			onDelete: 'cascade',
		}),
		group: this.belongsTo(() => Group, {
			foreignKey: 'group_id',
			onDelete: 'cascade',
		}),
		mod: this.belongsTo(() => Mod, {
			foreignKey: 'mod_id',
			onDelete: 'cascade',
		}),
	};
}
