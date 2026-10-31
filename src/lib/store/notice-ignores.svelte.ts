import { ConnectionStore } from '@7otion-tauri/orm';

import { NoticeIgnore } from '@/lib/models';
import { GamesStore } from '@/lib/store';

export class NoticeIgnoresStore extends ConnectionStore {
	readonly #gamesStore = GamesStore.get();
	readonly #rows = this.query(() =>
		NoticeIgnore.query().where('game_id', this.#gamesStore.currentId)
	);
	readonly #byKey = $derived(
		Map.groupBy(
			this.#rows.rows.filter(
				(row) => row.game_id === this.#gamesStore.currentId
			),
			(row) => row.key
		)
	);

	has(key: string): boolean {
		return this.#byKey.has(key);
	}

	async ignore(keys: readonly string[]): Promise<void> {
		const gameId = this.#gamesStore.currentId;
		await NoticeIgnore.createManyOrIgnore(
			keys.map((key) => ({ game_id: gameId, key }))
		);
	}

	async unignore(keys: readonly string[]): Promise<void> {
		const rows = keys.flatMap((key) => this.#byKey.get(key) ?? []);
		if (rows.length) await NoticeIgnore.deleteMany(rows);
	}
}
