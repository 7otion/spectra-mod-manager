import { Column, Model } from '@7otion-tauri/orm';

import { Game } from './game';
import { Launch } from './launch';

export const SAVE_METADATA_FORMAT = 2;

export type SaveExtra = Readonly<Record<string, unknown>>;

export type SaveMod = {
	game_ref: string;
	steam_ref: string | null;
	is_order_known: boolean;
};

export type SaveDetails = {
	save_name: string;
	saved_at: number;
	is_autosave: boolean;
	game_version: string;
	mods: SaveMod[];
	extra: SaveExtra;
};

export type SaveMetadata = {
	format: number;
	details: SaveDetails | null;
	error: string | null;
	slowExtra?: SaveExtra | null;
};

export class Save extends Model<typeof Save.schema> {
	static readonly schema = this.define({
		table: 'saves',
		columns: {
			id: Column.integer().primary().generated(),
			game_id: Column.integer(),
			file_name: Column.text(),
			metadata: Column.json<SaveMetadata>().nullable(),
			size_bytes: Column.integer(),
			modified_at: Column.date('unix'),
			launch_id: Column.integer().nullable(),
		},
	});

	static readonly relations = {
		game: this.belongsTo(() => Game, {
			foreignKey: 'game_id',
			onDelete: 'restrict',
		}),
		launch: this.belongsTo(() => Launch, {
			foreignKey: 'launch_id',
			onDelete: 'nullify',
		}),
	};

	get isRead(): boolean {
		return this.metadata?.format === SAVE_METADATA_FORMAT;
	}

	get details(): SaveDetails | null {
		return this.isRead ? (this.metadata?.details ?? null) : null;
	}

	get slowExtra(): SaveExtra | null | undefined {
		return this.isRead ? this.metadata?.slowExtra : undefined;
	}

	get savedAt(): Date {
		const details = this.details;
		return details ? new Date(details.saved_at * 1000) : this.modified_at;
	}
}
