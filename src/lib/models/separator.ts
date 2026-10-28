import { Column, Model, type Patch, type Transaction } from '@7otion-tauri/orm';

import { Tag, type TagColor } from './tag';

export class Separator extends Model<typeof Separator.schema> {
	static readonly schema = this.define({
		table: 'separators',
		columns: {
			id: Column.integer().primary().generated(),
			title: Column.text(),
			background_color: Column.text<TagColor>().nullable(),
			text_color: Column.text<TagColor>().nullable(),
		},
	});

	static readonly mutators = this.mutate({
		background_color: (value) => Tag.checkColor(value),
		text_color: (value) => Tag.checkColor(value),
	});

	static async createStyled(
		title: string,
		color: TagColor,
		tx: Transaction
	): Promise<Separator> {
		return Separator.create(
			{ title: title.trim(), background_color: color, text_color: null },
			tx
		);
	}

	static copyOf(
		source: Pick<Separator, 'title' | 'background_color' | 'text_color'>
	): Patch<Separator> {
		return {
			title: source.title,
			background_color: source.background_color,
			text_color: source.text_color,
		};
	}

	async restyle(
		this: Separator,
		title: string,
		color: TagColor
	): Promise<void> {
		await this.update({ title: title.trim(), background_color: color });
	}
}
