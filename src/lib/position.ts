const DIGITS = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz';

export const MAX_KEY_LENGTH = 50;

export type Keyed<Id> = {
	id: Id;
	key: string;
};

export type Positioned = {
	readonly position: string;
};

export type Rekeyable = Positioned & {
	id: number;
	draft(): { position: string };
};

export function keyBetween(a: string | null, b: string | null): string {
	if (a !== null && b !== null && a >= b)
		throw new Error(`"${a}" is not before "${b}"`);
	return midpoint(a ?? '', b);
}

export function keyAfter(last: string | null): string {
	return keyBetween(last, null);
}

export function keysBetween(
	a: string | null,
	b: string | null,
	count: number
): string[] {
	if (a !== null && b !== null && a >= b)
		throw new Error(`"${a}" is not before "${b}"`);
	const base = BigInt(DIGITS.length);
	const slots = BigInt(count + 1);
	let length = Math.max(a?.length ?? 0, b?.length ?? 0, 1);
	let low = valueOf(a ?? '', length);
	let high = b === null ? base ** BigInt(length) : valueOf(b, length);
	while (high - low < slots) {
		low *= base;
		high *= base;
		length++;
	}
	const keys: string[] = [];
	for (let index = 1; index <= count; index++)
		keys.push(keyOf(low + ((high - low) * BigInt(index)) / slots, length));
	return keys;
}

export function compareKeys(a: string, b: string): number {
	return Number(a > b) - Number(a < b);
}

export function spreadKeys(count: number): string[] {
	if (!Number.isInteger(count) || count < 0)
		throw new RangeError('count must be a non-negative integer');
	if (count === 0) return [];
	const base = DIGITS.length;
	let digits = 1;
	while (base ** digits <= count) digits++;
	const space = base ** digits;
	const keys: string[] = [];
	for (let index = 0; index < count; index++) {
		let value = Math.round(((index + 1) * space) / (count + 1));
		let key = '';
		for (let place = 0; place < digits; place++) {
			key = DIGITS[value % base] + key;
			value = Math.floor(value / base);
		}
		keys.push(key.replace(/0+$/, '') || DIGITS[1]);
	}
	return keys;
}

export function rekeyOrder<Id>(ordered: readonly Keyed<Id>[]): Map<Id, string> {
	const changes = new Map<Id, string>();
	if (ordered.some((item) => item.key.length > MAX_KEY_LENGTH)) {
		const keys = spreadKeys(ordered.length);
		ordered.forEach((item, index) => changes.set(item.id, keys[index]));
		return changes;
	}
	const kept = longestIncreasingRun(ordered.map((item) => item.key));
	let previous: string | null = null;
	let index = 0;
	while (index < ordered.length) {
		if (kept.has(index)) {
			previous = ordered[index].key;
			index++;
			continue;
		}
		let end = index;
		while (end < ordered.length && !kept.has(end)) end++;
		const next = end < ordered.length ? ordered[end].key : null;
		const keys = keysBetween(previous, next, end - index);
		for (let offset = 0; offset < keys.length; offset++)
			changes.set(ordered[index + offset].id, keys[offset]);
		previous = keys.at(-1) ?? previous;
		index = end;
	}
	return changes;
}

export function rekeyed<T extends Rekeyable>(ordered: readonly T[]): T[] {
	const changes = rekeyOrder(
		ordered.map((item) => ({ id: item.id, key: item.position }))
	);
	const moved = ordered.filter((item) => changes.has(item.id));
	for (const item of moved) item.draft().position = changes.get(item.id)!;
	return moved;
}

function longestIncreasingRun(keys: readonly string[]): Set<number> {
	const tails: number[] = [];
	const previous = keys.map(() => -1);
	for (let index = 0; index < keys.length; index++) {
		let low = 0;
		let high = tails.length;
		while (low < high) {
			const middle = (low + high) >> 1;
			if (keys[tails[middle]] < keys[index]) low = middle + 1;
			else high = middle;
		}
		previous[index] = low > 0 ? tails[low - 1] : -1;
		tails[low] = index;
	}
	const kept = new Set<number>();
	for (let index = tails.at(-1) ?? -1; index >= 0; index = previous[index])
		kept.add(index);
	return kept;
}

function midpoint(a: string, b: string | null): string {
	if (b !== null && a >= b) throw new Error(`"${a}" is not before "${b}"`);
	if (a.endsWith('0') || b?.endsWith('0'))
		throw new Error('position keys never end in 0');
	if (b !== null) {
		let shared = 0;
		while ((a[shared] ?? '0') === b[shared]) shared++;
		if (shared > 0)
			return (
				b.slice(0, shared) + midpoint(a.slice(shared), b.slice(shared))
			);
	}
	const digitA = a ? DIGITS.indexOf(a[0]) : 0;
	const digitB = b !== null ? DIGITS.indexOf(b[0]) : DIGITS.length;
	if (digitB - digitA > 1) return DIGITS[Math.round(0.5 * (digitA + digitB))];
	if (b !== null && b.length > 1) return b.slice(0, 1);
	return DIGITS[digitA] + midpoint(a.slice(1), null);
}

function valueOf(key: string, length: number): bigint {
	const base = BigInt(DIGITS.length);
	let value = BigInt(0);
	for (let place = 0; place < length; place++) {
		const digit = place < key.length ? DIGITS.indexOf(key[place]) : 0;
		value = value * base + BigInt(digit);
	}
	return value;
}

function keyOf(value: bigint, length: number): string {
	const base = BigInt(DIGITS.length);
	let rest = value;
	let key = '';
	for (let place = 0; place < length; place++) {
		key = DIGITS[Number(rest % base)] + key;
		rest /= base;
	}
	return key.replace(/0+$/, '');
}
