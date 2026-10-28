import { compareKeys, type Positioned } from '@/lib/position';

export class PositionOrder<T extends Positioned> {
	readonly #items: () => readonly T[];

	constructor(items: () => readonly T[]) {
		this.#items = items;
	}

	readonly sorted = $derived.by((): readonly T[] =>
		this.#items().toSorted((a, b) => compareKeys(a.position, b.position))
	);
}
