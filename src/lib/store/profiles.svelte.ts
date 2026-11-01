import { ConnectionStore, Model, type Transaction } from '@7otion-tauri/orm';

import { t } from '@/lib/i18n';
import { Profile } from '@/lib/models';
import { GamesStore, LoadOrderStore } from '@/lib/store';
import { copyName, isNameTaken } from '@/lib/utils';
import { unixNow } from '@/lib/values';

export class ProfilesStore extends ConnectionStore {
	readonly #gamesStore = GamesStore.get();
	readonly #loadOrderStore = LoadOrderStore.lazy();
	readonly #profiles = this.query(() =>
		Profile.query()
			.where('game_id', this.#gamesStore.currentId)
			.orderBy('position')
	);

	readonly list = $derived(this.#profiles.rows);
	readonly #byId = $derived(this.#profiles.collection.keyBy('id'));
	readonly active = $derived(
		this.list.find(
			(profile) =>
				profile.id === this.#gamesStore.current?.row?.active_profile_id
		) ?? null
	);

	async settled(): Promise<void> {
		await this.#profiles.settled();
	}

	byId(id: number): Profile | null {
		return this.#byId.get(id) ?? null;
	}

	isNameTaken(name: string, except?: Profile): boolean {
		return isNameTaken(this.list, (profile) => profile.name, name, except);
	}

	async create(
		name: string,
		copyOf: Profile | null,
		makeActive: boolean
	): Promise<void> {
		await this.createWith(
			name,
			copyOf
				? (created, tx) =>
						this.#loadOrderStore().copyEntries(copyOf, created, tx)
				: null,
			makeActive
		);
	}

	async createWith(
		name: string,
		fill: ((created: Profile, tx: Transaction) => Promise<unknown>) | null,
		makeActive: boolean
	): Promise<Profile> {
		const game = this.#gamesStore.current!;
		const profile = await Model.database.transaction(async (tx) => {
			const last = await Profile.query()
				.where('game_id', game.app_id)
				.orderBy('position', 'desc')
				.first(tx);
			const created = await Profile.create(
				{
					game_id: game.app_id,
					name: name.trim(),
					position: (last?.position ?? 0) + 1,
					last_used_at: null,
				},
				tx
			);
			if (fill) await fill(created, tx);
			return created;
		});
		if (makeActive) await this.activate(profile);
		return profile;
	}

	async activate(profile: Profile): Promise<void> {
		await this.#gamesStore.current!.row!.update({
			active_profile_id: profile.id,
		});
		await profile.update({ last_used_at: unixNow() });
	}

	async rename(profile: Profile, name: string): Promise<void> {
		await profile.update({ name: name.trim() });
	}

	async reorder(ids: readonly number[]): Promise<void> {
		const moved = ids.flatMap((id, index) => {
			const profile = this.#byId.get(id)!;
			if (profile.position === index + 1) return [];
			profile.draft().position = index + 1;
			return [profile];
		});
		await Profile.updateMany(moved);
	}

	async clone(profile: Profile): Promise<void> {
		const name = copyName(profile.name, (candidate) =>
			this.isNameTaken(candidate)
		);
		await this.create(name, profile, false);
	}

	async delete(profile: Profile): Promise<void> {
		await this.deleteMany([profile]);
	}

	async deleteMany(profiles: readonly Profile[]): Promise<void> {
		if (profiles.some((profile) => profile === this.active))
			throw new Error(t('profiles.deleteActiveError'));
		await Profile.deleteMany(profiles);
	}

	async copyInto(from: Profile, to: Profile): Promise<number> {
		return Model.database.transaction((tx) =>
			this.#loadOrderStore().copyEntries(from, to, tx)
		);
	}
}
