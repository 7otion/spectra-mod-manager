import { ConnectionStore, type Patch } from '@7otion-tauri/orm';
import { invoke } from '@tauri-apps/api/core';

import { Game, type Mod, Profile } from '@/lib/models';
import { nexusModPageUrl } from '@/lib/nexus-links';
import { SettingsStore } from '@/lib/store';
import { unixNow } from '@/lib/values';

export type GameSource = 'workshop' | 'nexus' | 'local';

export type SupportedGame = {
	app_id: number;
	family: string;
	series: string;
	title: string;
	name: string;
	cover: string;
	nexus_domain: string;
	sources: GameSource[];
	mods_folder: string;
	detected_path: string | null;
	editor: GameEditor | null;
};

export type GameEditor = {
	id: string;
	name: string;
};

type GameList = {
	games: SupportedGame[];
	is_fresh: boolean;
};

const ABSOLUTE_PATH = /^([a-z]:[\\/]|\\\\)/i;

export type GameEntry = SupportedGame & {
	row: Game | null;
	installPath: string | null;
	isInstalled: boolean;
	isPinned: boolean;
};

export class GamesStore extends ConnectionStore {
	readonly #settingsStore = SettingsStore.get();
	readonly #rows = this.query(() => Game.query());

	supported = $state.raw<readonly SupportedGame[]>([]);
	isDetected = $state(false);
	isBrowsing = $state(false);

	readonly #rowsByAppId = $derived(this.#rows.collection.keyBy('app_id'));

	readonly list = $derived<GameEntry[]>(
		this.supported.map((game) => {
			const row = this.#rowsByAppId.get(game.app_id) ?? null;
			const installPath = row?.install_path ?? game.detected_path;
			return {
				...game,
				row,
				installPath,
				isInstalled: installPath !== null,
				isPinned: row?.pin_position != null,
			};
		})
	);
	readonly #byAppId = $derived(Map.groupBy(this.list, (game) => game.app_id));
	readonly #byNexusDomain = $derived(
		Map.groupBy(this.list, (game) => game.nexus_domain)
	);

	readonly current = $derived(
		this.byAppId(this.#settingsStore.current?.current_game_id ?? null)
	);
	readonly currentId = $derived(this.current?.app_id ?? 0);
	readonly hasWorkshop = $derived(
		this.current?.sources.includes('workshop') ?? false
	);

	readonly pinned = $derived(
		this.list
			.filter((game) => game.isPinned)
			.sort((a, b) => a.row!.pin_position! - b.row!.pin_position!)
	);

	readonly recent = $derived(
		this.list
			.filter((game) => game.row?.last_opened_at)
			.sort(
				(a, b) =>
					b.row!.last_opened_at!.getTime() -
					a.row!.last_opened_at!.getTime()
			)
	);

	readonly isReady = $derived(
		this.isDetected && this.#rows.loaded && this.#settingsStore.isLoaded
	);

	constructor() {
		super();
		void this.detect();
	}

	byAppId(appId: number | null): GameEntry | null {
		if (appId === null) return null;
		return this.#byAppId.get(appId)?.[0] ?? null;
	}

	byNexusDomain(domain: string): GameEntry | null {
		return this.#byNexusDomain.get(domain)?.[0] ?? null;
	}

	nexusPageUrl(modId: string | number): string {
		return nexusModPageUrl(this.current!.nexus_domain, modId);
	}

	folderPathOf(mod: Mod): string | null {
		const modsDir = this.#settingsStore.current?.mods_dir;
		const game = this.byAppId(mod.game_id);
		if (
			mod.folder === null ||
			ABSOLUTE_PATH.test(mod.folder) ||
			!modsDir ||
			!game
		)
			return mod.folder;
		return `${modsDir}\\${game.mods_folder}\\${mod.folder}`;
	}

	async open(game: GameEntry): Promise<void> {
		const row = await GamesStore.upsert(game.app_id, {
			last_opened_at: unixNow(),
		});
		if (row.active_profile_id === null) {
			const profile = await Profile.firstOrCreate(
				{ game_id: game.app_id },
				{ name: 'Default', position: 1, last_used_at: null }
			);
			await row.update({ active_profile_id: profile.id });
		}
		await this.#settingsStore.current!.update({
			current_game_id: game.app_id,
		});
		this.isBrowsing = false;
	}

	async close(): Promise<void> {
		await this.#settingsStore.current!.update({ current_game_id: null });
	}

	async togglePin(game: GameEntry): Promise<void> {
		if (game.isPinned) {
			await game.row!.update({ pin_position: null });
			return;
		}
		const last = this.pinned.at(-1)?.row!.pin_position ?? 0;
		await GamesStore.upsert(game.app_id, { pin_position: last + 1 });
	}

	async setFolder(game: GameEntry, path: string): Promise<void> {
		await invoke('check_game_folder', { app_id: game.app_id, path });
		await GamesStore.upsert(game.app_id, { install_path: path });
	}

	static matches(game: SupportedGame, query: string): boolean {
		return `${game.series} ${game.title}`
			.toLowerCase()
			.includes(query.trim().toLowerCase());
	}

	private async detect(): Promise<void> {
		const list = await this.listGames();
		if (!list.is_fresh)
			this.supported = await invoke<SupportedGame[]>('detect_games');
	}

	private async listGames(): Promise<GameList> {
		try {
			const list = await invoke<GameList>('list_games');
			this.supported = list.games;
			return list;
		} finally {
			this.isDetected = true;
		}
	}

	private static async upsert(
		appId: number,
		values: Patch<Game>
	): Promise<Game> {
		const row = await Game.firstOrCreate(
			{ app_id: appId },
			{
				active_profile_id: null,
				install_path: null,
				pin_position: null,
				last_opened_at: null,
				scanned_at: null,
				steam_synced_at: null,
				schema_offered_at: null,
			}
		);
		await row.update(values);
		return row;
	}
}
