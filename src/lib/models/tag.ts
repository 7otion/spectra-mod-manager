import { Column, Model, type ModelEvents } from '@7otion-tauri/orm';

import { type Hex, isHex } from '@/lib/color';
import { isOneOf } from '@/lib/values';

import { ModTag } from './mod-tag';

export const TAG_PRESETS = [
	'ash',
	'pink',
	'blood',
	'ember',
	'gold',
	'emerald',
	'teal',
	'sapphire',
	'amethyst',
] as const;
export type TagPreset = (typeof TAG_PRESETS)[number];
export type TagColor = TagPreset | Hex;

export class Tag extends Model<typeof Tag.schema> {
	static readonly schema = this.define({
		table: 'tags',
		columns: {
			id: Column.integer().primary().generated(),
			game_id: Column.integer(),
			name: Column.text(),
			color: Column.text<TagColor>().nullable(),
		},
	});

	static readonly mutators = this.mutate({
		color: (value) => Tag.checkColor(value),
	});

	static readonly events: ModelEvents<Tag> = {
		'delete:before': async (written, tx) => {
			const ids = written.map(([tag]) => tag.id);
			await ModTag.query().whereIn('tag_id', ids).delete(tx);
		},
	};

	static isPreset(value: string): value is TagPreset {
		return isOneOf(TAG_PRESETS, value);
	}

	static checkColor(value: TagColor | null): TagColor | null {
		if (value === null || Tag.isPreset(value) || isHex(value)) return value;
		throw new Error(`"${value}" is not a valid colour.`);
	}
}
