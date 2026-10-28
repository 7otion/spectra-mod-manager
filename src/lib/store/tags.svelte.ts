import { ConnectionStore } from '@7otion-tauri/orm';

import { Tag, type TagColor } from '@/lib/models';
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
}
