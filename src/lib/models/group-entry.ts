import { Column, Model, type ModelEvents } from '@7otion-tauri/orm';

import { Group } from './group';
import { Mod } from './mod';
import { ProfileGroupDisabled } from './profile-group-disabled';
import { Separator } from './separator';

export class GroupEntry extends Model<typeof GroupEntry.schema> {
	static readonly schema = this.define({
		table: 'group_entries',
		columns: {
			id: Column.integer().primary().generated(),
			group_id: Column.integer(),
			position: Column.text(),
			collapsed: Column.boolean(),
			mod_id: Column.integer().nullable(),
			separator_id: Column.integer().nullable(),
		},
	});

	static readonly relations = {
		group: this.belongsTo(() => Group, {
			foreignKey: 'group_id',
			onDelete: 'cascade',
		}),
		mod: this.belongsTo(() => Mod, {
			foreignKey: 'mod_id',
			onDelete: 'cascade',
		}),
		separator: this.belongsTo(() => Separator, {
			foreignKey: 'separator_id',
			onDelete: 'restrict',
		}),
	};

	static readonly events: ModelEvents<GroupEntry> = {
		'save:before': async (written) => {
			for (const [entry] of written) {
				const { mod_id, separator_id } = entry.draft();
				if ((mod_id === null) === (separator_id === null))
					throw new Error(
						'A group entry must point at exactly one mod or separator.'
					);
			}
		},
		'delete:before': async (written, tx) => {
			for (const [entry] of written) {
				if (entry.mod_id === null) continue;
				await ProfileGroupDisabled.query()
					.where('group_id', entry.group_id)
					.where('mod_id', entry.mod_id)
					.delete(tx);
			}
		},
		'delete:after': async (written, tx) => {
			const separatorIds = written.flatMap(([entry]) =>
				entry.separator_id === null ? [] : [entry.separator_id]
			);
			if (!separatorIds.length) return;
			await Separator.query().whereIn('id', separatorIds).delete(tx);
		},
	};
}
