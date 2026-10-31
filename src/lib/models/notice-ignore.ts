import { Column, Model } from '@7otion-tauri/orm';

export class NoticeIgnore extends Model<typeof NoticeIgnore.schema> {
	static readonly schema = this.define({
		table: 'notice_ignores',
		columns: {
			id: Column.integer().primary().generated(),
			game_id: Column.integer(),
			key: Column.text(),
		},
	});
}
