export class PositionOrder<T extends { readonly position: string }> {
	readonly #items: () => readonly T[];

	constructor(items: () => readonly T[]) {
		this.#items = items;
	}

	readonly sorted = $derived.by((): readonly T[] =>
		this.#items().toSorted((a, b) => compareKeys(a.position, b.position))
	);
}

function compareKeys(a: string, b: string): number {
	return Number(a > b) - Number(a < b);
}
