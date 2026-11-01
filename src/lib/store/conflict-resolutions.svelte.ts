import { ConnectionStore, Model, type Transaction } from '@7otion-tauri/orm';

import { ConflictResolution, type ConflictResolutionKind } from '@/lib/models';

export type ResolutionItem = {
	winner_mod_id: number;
	loser_mod_id: number;
	item: string;
	fingerprint: string;
};

export class ConflictResolutionsStore extends ConnectionStore {
	readonly #rows = this.query(() => ConflictResolution.query());

	get list(): readonly ConflictResolution[] {
		return this.#rows.rows;
	}

	async resolve(
		kind: ConflictResolutionKind,
		items: readonly ResolutionItem[]
	): Promise<() => Promise<void>> {
		const existing = Map.groupBy(
			this.list.filter((row) => row.kind === kind),
			ConflictResolutionsStore.identity
		);
		const changed: ConflictResolution[] = [];
		const previous: Record<number, string> = {};
		const fresh = items.flatMap((item) => {
			const [row] =
				existing.get(ConflictResolutionsStore.identity(item)) ?? [];
			if (!row) return [{ kind, ...item }];
			if (row.fingerprint !== item.fingerprint) {
				previous[row.id] = row.fingerprint;
				changed.push(row.fill({ fingerprint: item.fingerprint }));
			}
			return [];
		});
		const created = await Model.database.transaction(async (tx) => {
			if (changed.length)
				await ConflictResolution.updateMany(changed, tx);
			return fresh.length
				? ConflictResolution.createManyOrIgnore(
						fresh,
						{
							uniqueBy: [
								'kind',
								'winner_mod_id',
								'loser_mod_id',
								'item',
							],
						},
						tx
					)
				: [];
		});
		return async () => {
			const restored = this.list.flatMap((row) =>
				row.id in previous
					? [row.fill({ fingerprint: previous[row.id] })]
					: []
			);
			await Model.database.transaction(async (tx) => {
				await ConflictResolutionsStore.deleteIds(
					created.map((row) => row.id),
					tx
				);
				if (restored.length)
					await ConflictResolution.updateMany(restored, tx);
			});
		};
	}

	async unresolve(ids: readonly number[]): Promise<void> {
		await ConflictResolutionsStore.deleteIds(ids);
	}

	private static async deleteIds(
		ids: readonly number[],
		tx?: Transaction
	): Promise<void> {
		if (ids.length)
			await ConflictResolution.query()
				.whereIn('id', [...ids])
				.delete(tx);
	}

	private static identity(item: ResolutionItem): string {
		return `${item.winner_mod_id}:${item.loser_mod_id}:${item.item}`;
	}
}
