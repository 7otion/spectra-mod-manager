export function isOneOf<T extends string>(
	values: readonly T[],
	value: unknown
): value is T {
	return values.some((candidate) => candidate === value);
}

export function oneOf<T extends string>(
	values: readonly T[],
	label: string
): (value: T) => T {
	return (value) => {
		if (!isOneOf(values, value))
			throw new Error(`"${value}" is not a valid ${label}.`);
		return value;
	};
}

export function unixNow(): number {
	return Math.floor(Date.now() / 1000);
}

export function fromUnix(seconds: number): Date {
	return new Date(seconds * 1000);
}

export function toUnix(date: Date): number;
export function toUnix(date: Date | null): number | null;
export function toUnix(date: Date | null): number | null {
	return date === null ? null : Math.floor(date.getTime() / 1000);
}
