import { untrack } from 'svelte';

import { NoticesStore, type Notice } from '@/lib/store';

export type ResolvedNoticesOptions = {
	list: () => readonly Notice[];
	ignored: () => readonly Notice[];
	scopeKey: () => string;
};

const RESOLVED_MS = 2000;

export class ResolvedNotices {
	#lingering = $state.raw<readonly Notice[]>([]);
	#known: Record<string, Notice> = {};
	#knownScope = '';
	#timers: ReturnType<typeof setTimeout>[] = [];

	constructor(options: ResolvedNoticesOptions) {
		$effect(() => {
			const current = options.list();
			const ignored = options.ignored();
			const scope = options.scopeKey();
			untrack(() => this.track(current, ignored, scope));
		});

		$effect(() => () => {
			for (const timer of this.#timers) clearTimeout(timer);
		});
	}

	get lingering(): readonly Notice[] {
		return this.#lingering;
	}

	private track(
		current: readonly Notice[],
		ignored: readonly Notice[],
		scope: string
	): void {
		const previous = this.#known;
		this.#known = Object.fromEntries(
			current.map((notice) => [notice.key, notice])
		);
		if (scope !== this.#knownScope) {
			this.#knownScope = scope;
			return;
		}
		const ignoredKeys = Object.fromEntries(
			ignored.flatMap((notice) =>
				NoticesStore.ignoreKeysOf(notice).map((key) => [key, true])
			)
		);
		const gone = Object.values(previous).filter(
			(notice) =>
				!(notice.key in this.#known) &&
				!NoticesStore.ignoreKeysOf(notice).every(
					(key) => key in ignoredKeys
				)
		);
		if (!gone.length) return;
		this.#lingering = [...this.#lingering, ...gone];
		const timer = setTimeout(() => {
			this.#timers = this.#timers.filter((other) => other !== timer);
			this.#lingering = this.#lingering.filter(
				(notice) => !gone.includes(notice)
			);
		}, RESOLVED_MS);
		this.#timers.push(timer);
	}
}
