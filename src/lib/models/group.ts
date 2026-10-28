import { Column, Model, type ModelEvents } from '@7otion-tauri/orm';

import { GroupEntry } from './group-entry';
import { LaunchEntry } from './launch-entry';
import { ProfileEntry } from './profile-entry';
import { ProfileGroupDisabled } from './profile-group-disabled';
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

	static readonly events: ModelEvents<Group> = {
		'delete:before': async (written, tx) => {
			const ids = written.map(([group]) => group.id);
			await ProfileEntry.query().whereIn('group_id', ids).delete(tx);
			await ProfileGroupDisabled.query()
				.whereIn('group_id', ids)
				.delete(tx);
			const entries = await GroupEntry.query()
				.whereIn('group_id', ids)
				.toArray(tx);
			await GroupEntry.deleteMany(entries, tx);
			await LaunchEntry.query()
				.whereIn('group_id', ids)
				.update({ group_id: null }, tx);
		},
	};
}
