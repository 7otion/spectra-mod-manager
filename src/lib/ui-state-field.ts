import { isOneOf } from '@/lib/values';

export type UiStateValue = string | number | boolean | null;

export class UiStateField<T extends UiStateValue> {
	readonly key: string;
	readonly initial: T;
	readonly is: (value: UiStateValue) => value is T;

	constructor(
		key: string,
		initial: T,
		is: (value: UiStateValue) => value is T
	) {
		this.key = key;
		this.initial = initial;
		this.is = is;
	}

	static boolean(key: string, initial: boolean): UiStateField<boolean> {
		return new UiStateField(
			key,
			initial,
			(value): value is boolean => typeof value === 'boolean'
		);
	}

	static number(key: string, initial: number): UiStateField<number> {
		return new UiStateField(
			key,
			initial,
			(value): value is number => typeof value === 'number'
		);
	}

	static oneOf<T extends string>(
		key: string,
		values: readonly T[],
		initial: NoInfer<T>
	): UiStateField<T> {
		return new UiStateField(key, initial, (value): value is T =>
			isOneOf(values, value)
		);
	}
}
