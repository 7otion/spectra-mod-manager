type Sample = {
	at: number;
	bytes: number;
};

export class TransferRate {
	readonly #windowMs: number;
	readonly #minSpanMs: number;

	#samples = $state.raw<readonly Sample[]>([]);

	constructor(windowMs: number, minSpanMs = 0) {
		this.#windowMs = windowMs;
		this.#minSpanMs = minSpanMs;
	}

	readonly bytesPerSecond = $derived.by((): number | null => {
		const [first] = this.#samples;
		const last = this.#samples.at(-1);
		if (!first || !last) return null;
		const span = last.at - first.at;
		if (span === 0 || span < this.#minSpanMs) return null;
		const rate = ((last.bytes - first.bytes) * 1000) / span;
		return rate > 0 ? rate : null;
	});

	sample(bytes: number): void {
		const at = Date.now();
		this.#samples = [
			...this.#samples.filter(
				(sample) => at - sample.at <= this.#windowMs
			),
			{ at, bytes },
		];
	}

	reset(): void {
		this.#samples = [];
	}
}
