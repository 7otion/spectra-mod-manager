import { Column, Model } from '@7otion-tauri/orm';

import type { MessageKey } from '@/lib/i18n/message-key';
import { workshopPageUrl } from '@/lib/steam-links';
import { oneOf } from '@/lib/values';

import { Game } from './game';
import { ModDependency } from './mod-dependency';

export const MOD_SOURCES = ['steam', 'nexus', 'manual', 'base'] as const;
export type ModSource = (typeof MOD_SOURCES)[number];

type ProblemCode<Key> = Key extends `problems.${infer Code}` ? Code : never;
export type ModProblem = ProblemCode<MessageKey>;

export type LaunchMod = {
	folder: string;
	game_files: readonly string[];
};

export class Mod extends Model<typeof Mod.schema> {
	static readonly schema = this.define({
		table: 'mods',
		columns: {
			id: Column.integer().primary().generated(),
			game_id: Column.integer(),
			source: Column.text<ModSource>(),
			source_ref: Column.text(),
			title: Column.text(),
			custom_title: Column.text().nullable(),
			description: Column.text().nullable(),
			author_name: Column.text().nullable(),
			author_ref: Column.text().nullable(),
			version: Column.text().nullable(),
			remote_version: Column.text().nullable(),
			page_url: Column.text().nullable(),
			preview_url: Column.text().nullable(),
			preview_file: Column.text().nullable(),
			custom_preview_file: Column.text().nullable(),
			folder: Column.text().nullable(),
			problem: Column.text<ModProblem>().nullable(),
			size_bytes: Column.integer().nullable(),
			published_at: Column.date('unix').nullable(),
			remote_updated_at: Column.date('unix').nullable(),
			installed_updated_at: Column.date('unix').nullable(),
			seen_updated_at: Column.date('unix').nullable(),
			nexus_mod_id: Column.integer().nullable(),
			nexus_file_id: Column.integer().nullable(),
			added_at: Column.date('unix').nullable(),
			missing_since: Column.date('unix').nullable(),
		},
	});

	static readonly mutators = this.mutate({
		source: oneOf(MOD_SOURCES, 'mod source'),
	});

	static readonly relations = {
		game: this.belongsTo(() => Game, {
			foreignKey: 'game_id',
			onDelete: 'restrict',
		}),
	};

	get displayTitle(): string {
		return this.custom_title ?? this.title;
	}

	get webPageUrl(): string | null {
		if (this.page_url) return this.page_url;
		return this.source === 'steam'
			? workshopPageUrl(this.source_ref)
			: null;
	}

	get coverFile(): string | null {
		return this.custom_preview_file ?? this.preview_file;
	}

	get isMissing(): boolean {
		return this.missing_since !== null;
	}

	get isBroken(): boolean {
		return this.isMissing || this.problem !== null;
	}

	launchModOf(gameFiles: readonly string[]): LaunchMod | null {
		if (this.isBroken || this.folder === null || !gameFiles.length)
			return null;
		return { folder: this.folder, game_files: gameFiles };
	}

	requirementKeysOf(gameFiles: readonly string[]): string[] {
		return [
			...(this.source === 'steam'
				? [ModDependency.requirementKeyOf('steam', this.source_ref)]
				: []),
			...gameFiles.map((gameFile) =>
				ModDependency.requirementKeyOf('game', gameFile)
			),
			...(this.nexus_mod_id === null
				? []
				: [
						ModDependency.requirementKeyOf(
							'nexus',
							String(this.nexus_mod_id)
						),
					]),
		];
	}

	get hasUnseenUpdate(): boolean {
		return (
			this.remote_updated_at !== null &&
			this.seen_updated_at !== null &&
			this.remote_updated_at.getTime() > this.seen_updated_at.getTime()
		);
	}

	get updatedAt(): Date | null {
		return this.remote_updated_at ?? this.added_at;
	}
}
