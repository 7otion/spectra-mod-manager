import { ConnectionStore } from '@7otion-tauri/orm';

import { NoticeIgnore } from '@/lib/models';
import { GamesStore } from '@/lib/store';

export class NoticeIgnoresStore extends ConnectionStore {
	readonly #gamesStore = GamesStore.get();
	readonly #rows = this.query(() =>
		NoticeIgnore.query().where('game_id', this.#gamesStore.currentId)
	);
	readonly #byKey = $derived(
		Object.fromEntries(
			this.#rows.rows
				.filter((row) => row.game_id === this.#gamesStore.currentId)
				.map((row) => [row.key, row])
		)
	);
	readonly keys = $derived(Object.keys(this.#byKey));

	has(key: string): boolean {
		return key in this.#byKey;
	}

	async settled(): Promise<void> {
		await this.#rows.settled();
	}

	async ignore(keys: readonly string[]): Promise<() => Promise<void>> {
		const gameId = this.#gamesStore.currentId;
		const created = await NoticeIgnore.createManyOrIgnore(
			keys.map((key) => ({ game_id: gameId, key })),
			{ uniqueBy: ['game_id', 'key'] }
		);
		return async () => {
			if (created.length)
				await NoticeIgnore.query()
					.whereIn(
						'id',
						created.map((row) => row.id)
					)
					.delete();
		};
	}

	async unignore(keys: readonly string[]): Promise<void> {
		if (keys.length)
			await NoticeIgnore.query()
				.where('game_id', this.#gamesStore.currentId)
				.whereIn('key', [...keys])
				.delete();
	}
}
