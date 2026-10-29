import {
	ConnectionStore,
	type Patch,
	type Transaction,
} from '@7otion-tauri/orm';

import { ModTag, Tag, type Mod, type TagColor } from '@/lib/models';
import { GamesStore } from '@/lib/store';
import { isNameTaken } from '@/lib/utils';

export class TagsStore extends ConnectionStore {
	readonly #gamesStore = GamesStore.get();
	readonly #tags = this.query(() =>
		Tag.query().where('game_id', this.#gamesStore.currentId).orderBy('name')
	);

	readonly list = $derived(this.#tags.rows);
	readonly #byId = $derived(this.#tags.collection.keyBy('id'));

	byId(id: number): Tag | null {
		return this.#byId.get(id) ?? null;
	}

	isNameTaken(name: string, except?: Tag): boolean {
		return isNameTaken(this.list, (tag) => tag.name, name, except);
	}

	async create(name: string, color: TagColor = 'ash'): Promise<Tag> {
		return await Tag.create({
			game_id: this.#gamesStore.current!.app_id,
			name: name.trim(),
			color,
		});
	}

	async rename(tag: Tag, name: string): Promise<void> {
		await tag.update({ name: name.trim() });
	}

	async recolor(tag: Tag, color: TagColor): Promise<void> {
		await tag.update({ color });
	}

	async delete(tag: Tag): Promise<void> {
		await tag.delete();
	}

	async applyTags(
		gameId: number,
		tagged: readonly { mod: Mod; names: readonly string[] }[],
		tx: Transaction
	): Promise<void> {
		const names = TagsStore.unique(tagged.flatMap(({ names }) => names));
		if (!names.length) return;
		const existing = await Tag.query().where('game_id', gameId).toArray(tx);
		const missing = names.filter(
			(name) =>
				!existing.some(
					(tag) => tag.name.toLowerCase() === name.toLowerCase()
				)
		);
		const tags = [
			...existing,
			...(await Tag.createMany(
				missing.map((name): Patch<Tag> => ({
					game_id: gameId,
					name,
					color: 'ash',
				})),
				tx
			)),
		];
		const pairs = tagged.flatMap(({ mod, names }) =>
			TagsStore.unique(names).flatMap((name) => {
				const tag = tags.find(
					(tag) => tag.name.toLowerCase() === name.toLowerCase()
				);
				return tag ? [{ mod_id: mod.id, tag_id: tag.id }] : [];
			})
		);
		const present = Map.groupBy(
			await ModTag.query()
				.whereIn(
					'mod_id',
					pairs.map((pair) => pair.mod_id)
				)
				.toArray(tx),
			(row) => TagsStore.pairKey(row.mod_id, row.tag_id)
		);
		const added = Map.groupBy(
			pairs.filter(
				(pair) =>
					!present.has(TagsStore.pairKey(pair.mod_id, pair.tag_id))
			),
			(pair) => TagsStore.pairKey(pair.mod_id, pair.tag_id)
		);
		await ModTag.createMany(
			[...added.values()].map(([pair]) => pair),
			tx
		);
	}

	private static pairKey(modId: number, tagId: number): string {
		return `${modId}:${tagId}`;
	}

	private static unique(names: readonly string[]): string[] {
		return names.filter((name, index) => names.indexOf(name) === index);
	}
}
