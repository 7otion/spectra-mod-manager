import { ConnectionStore } from '@7otion-tauri/orm';
import { invoke } from '@tauri-apps/api/core';
import { untrack } from 'svelte';

import { TOTAL_WAR } from '@/games/families';
import { Save, type SaveExtra } from '@/lib/models';
import { GamesStore, SavesStore } from '@/lib/store';

export const UNREADABLE_CAMPAIGN = 'unreadable';

export type CampaignSave = {
	campaign_id: string;
	campaign: string;
	faction_key: string;
	faction: string;
	race: string | null;
	turn: number;
	season: string;
	is_ironman: boolean;
	started_at: number;
	regions: string[];
	mod_turns: Record<string, number>;
	map: string | null;
	portrait: string | null;
	flag: string | null;
	flag_small: string | null;
};

export type Campaign = {
	id: string;
	saves: Save[];
	latest: Save;
	details: CampaignSave | null;
	isDimmed: boolean;
};

export type SaveListItem =
	{ kind: 'save'; save: Save } | { kind: 'run'; key: string; saves: Save[] };

export type FactionFilter = { kind: 'faction' | 'race'; value: string };

type CampaignSlowSave = {
	difficulty: string;
};

const MIN_RUN_LENGTH = 2;

export function campaignOf(save: Save | null): CampaignSave | null {
	return (save?.details?.extra as CampaignSave | undefined) ?? null;
}

export function difficultyOf(save: Save): string | null | undefined {
	const slowExtra = save.slowExtra;
	if (!slowExtra) return slowExtra;
	return (slowExtra as CampaignSlowSave).difficulty;
}

export class TotalWarSavesStore extends ConnectionStore {
	readonly #gamesStore = GamesStore.get();
	readonly #savesStore = SavesStore.get();

	#isReadingSlowExtras = false;
	#isSlowExtraDue = false;
	search = $state('');
	factionFilter = $state<FactionFilter | null>(null);
	isNamedOnly = $state(false);
	expandedRuns = $state<string[]>([]);

	readonly #query = $derived(this.search.trim().toLowerCase());
	readonly #matchingIds = $derived(
		Map.groupBy(
			this.#savesStore.list.filter((save) => this.matches(save)),
			(save) => save.id
		)
	);
	readonly campaigns = $derived.by((): Campaign[] => {
		const groups = Map.groupBy(this.#savesStore.list, (save) =>
			TotalWarSavesStore.campaignIdOf(save)
		);
		const campaigns: Campaign[] = [];
		for (const [id, saves] of groups) {
			if (id === UNREADABLE_CAMPAIGN) continue;
			const sorted = saves.toSorted(SavesStore.newestFirst);
			campaigns.push({
				id,
				saves: sorted,
				latest: sorted[0],
				details: campaignOf(sorted[0]),
				isDimmed: !sorted.some((save) =>
					this.#matchingIds.has(save.id)
				),
			});
		}
		return campaigns.sort((a, b) => this.compareCampaigns(a, b));
	});
	readonly unreadable = $derived(
		this.#savesStore.list
			.filter(
				(save) =>
					TotalWarSavesStore.campaignIdOf(save) ===
					UNREADABLE_CAMPAIGN
			)
			.toSorted(SavesStore.newestFirst)
	);
	readonly factions = $derived(
		[
			...Map.groupBy(
				this.#savesStore.list.flatMap(
					(save) => campaignOf(save)?.faction ?? []
				),
				(faction) => faction
			).keys(),
		].sort()
	);
	readonly races = $derived(
		[
			...Map.groupBy(
				this.#savesStore.list.flatMap(
					(save) => campaignOf(save)?.race ?? []
				),
				(race) => race
			).keys(),
		].sort()
	);
	readonly campaignId = $derived.by(() => {
		const chosen = this.#savesStore.selected;
		if (chosen) return TotalWarSavesStore.campaignIdOf(chosen);
		return (
			(
				this.campaigns.find((campaign) => !campaign.isDimmed) ??
				this.campaigns[0]
			)?.id ?? (this.unreadable.length ? UNREADABLE_CAMPAIGN : null)
		);
	});
	readonly campaign = $derived(
		this.campaigns.find((campaign) => campaign.id === this.campaignId) ??
			null
	);
	readonly campaignSaves = $derived.by((): Save[] => {
		const saves =
			this.campaignId === UNREADABLE_CAMPAIGN
				? this.unreadable
				: (this.campaign?.saves ?? []);
		const shown = saves.filter((save) => this.#matchingIds.has(save.id));
		return this.#savesStore.sort === 'oldest' ? shown.toReversed() : shown;
	});
	readonly listedSaves = $derived(
		this.isNamedOnly
			? this.campaignSaves.filter((save) => !save.details?.is_autosave)
			: this.campaignSaves
	);
	readonly listItems = $derived.by((): SaveListItem[] => {
		const items: SaveListItem[] = [];
		let run: Save[] = [];
		const flush = () => {
			const key = String(Math.min(...run.map((save) => save.id)));
			const isOpen =
				this.expandedRuns.includes(key) ||
				run.some((save) => save.id === this.selected?.id);
			if (run.length >= MIN_RUN_LENGTH && !isOpen)
				items.push({ kind: 'run', key, saves: run });
			else for (const save of run) items.push({ kind: 'save', save });
			run = [];
		};
		for (const [index, save] of this.listedSaves.entries()) {
			const isRunSave = save.details?.is_autosave && index > 0;
			if (isRunSave) {
				run.push(save);
				continue;
			}
			flush();
			items.push({ kind: 'save', save });
		}
		flush();
		return items;
	});
	readonly timeline = $derived(
		this.listedSaves.toSorted(
			(a, b) =>
				(campaignOf(a)?.turn ?? 0) - (campaignOf(b)?.turn ?? 0) ||
				a.savedAt.getTime() - b.savedAt.getTime()
		)
	);
	readonly selected = $derived(
		this.campaignSaves.find(
			(save) => save.id === this.#savesStore.selectedId
		) ??
			this.campaignSaves[0] ??
			null
	);

	constructor() {
		super();
		$effect(() => {
			void this.#gamesStore.currentId;
			untrack(() => this.reset());
		});
		$effect(() => {
			void this.#savesStore.list;
			untrack(() => void this.readSlowExtras());
		});
	}

	selectCampaign(id: string): void {
		const saves =
			id === UNREADABLE_CAMPAIGN
				? this.unreadable
				: this.campaigns.find((campaign) => campaign.id === id)?.saves;
		const first = saves?.[0];
		if (first) this.#savesStore.selectedId = first.id;
	}

	select(save: Save): void {
		this.#savesStore.selectedId = save.id;
	}

	step(offset: number): void {
		const index = this.timeline.findIndex(
			(save) => save.id === this.selected?.id
		);
		const next = this.timeline[index + offset];
		if (next) this.#savesStore.selectedId = next.id;
	}

	openRun(key: string): void {
		this.expandedRuns = [...this.expandedRuns, key];
	}

	private reset(): void {
		this.factionFilter = null;
		this.expandedRuns = [];
	}

	private async readSlowExtras(): Promise<void> {
		if (this.#isReadingSlowExtras) {
			this.#isSlowExtraDue = true;
			return;
		}
		this.#isReadingSlowExtras = true;
		try {
			do {
				this.#isSlowExtraDue = false;
				await this.readNextSlowExtras();
			} while (this.#isSlowExtraDue);
		} finally {
			this.#isReadingSlowExtras = false;
		}
	}

	private async readNextSlowExtras(): Promise<void> {
		for (;;) {
			const game = this.#gamesStore.current;
			if (game?.family !== TOTAL_WAR || !game.installPath) return;
			const save = this.#savesStore.list
				.filter((save) => save.details && save.slowExtra === undefined)
				.reduce<Save | null>(
					(newest, save) =>
						newest && SavesStore.newestFirst(newest, save) <= 0
							? newest
							: save,
					null
				);
			if (!save) return;
			const before = save.metadata;
			const slowExtra = await invoke<SaveExtra>('read_save_slow_extra', {
				app_id: game.app_id,
				install_path: game.installPath,
				file_name: save.file_name,
			}).catch(() => null);
			if (!save.exists || save.metadata !== before || !save.details)
				continue;
			const campaignId = TotalWarSavesStore.campaignIdOf(save);
			const sameCampaign =
				slowExtra === null
					? []
					: this.#savesStore.list.filter(
							(other) =>
								other !== save &&
								TotalWarSavesStore.campaignIdOf(other) ===
									campaignId &&
								other.slowExtra === undefined
						);
			const targets = [save, ...sameCampaign];
			for (const target of targets)
				target.fill({ metadata: { ...target.metadata!, slowExtra } });
			await Save.updateMany(targets);
		}
	}

	private matches(save: Save): boolean {
		if (!this.#savesStore.passesFilter(save, this.#savesStore.filter))
			return false;
		const campaign = campaignOf(save);
		const factionFilter = this.factionFilter;
		if (factionFilter) {
			const value =
				factionFilter.kind === 'faction'
					? campaign?.faction
					: campaign?.race;
			if (value !== factionFilter.value) return false;
		}
		if (!this.#query) return true;
		const text = [
			save.file_name,
			save.details?.save_name,
			campaign?.faction,
			campaign?.race,
			campaign?.campaign,
			campaign ? `turn ${campaign.turn}` : null,
		]
			.filter(Boolean)
			.join(' ')
			.toLowerCase();
		return text.includes(this.#query);
	}

	private compareCampaigns(a: Campaign, b: Campaign): number {
		switch (this.#savesStore.sort) {
			case 'newest':
				return SavesStore.newestFirst(a.latest, b.latest);
			case 'oldest':
				return SavesStore.newestFirst(b.latest, a.latest);
			case 'name':
				return (a.details?.faction ?? '').localeCompare(
					b.details?.faction ?? ''
				);
		}
	}

	private static campaignIdOf(save: Save): string {
		return campaignOf(save)?.campaign_id ?? UNREADABLE_CAMPAIGN;
	}
}
