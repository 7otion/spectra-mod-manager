import { Store } from '@7otion-tauri/orm';
import { check, type Update } from '@tauri-apps/plugin-updater';
import { untrack } from 'svelte';

import { logError, unixNow } from '@/lib/utils';

import { UiStateStore, type UiStateField } from './ui-state.svelte';

const CHECK_INTERVAL_SECONDS = 3 * 60 * 60;

export class AppUpdateStore extends Store {
	private static readonly checkedAtField: UiStateField<number> = {
		key: 'app.update_checked_at',
		initial: 0,
		is: (value): value is number => typeof value === 'number',
	};

	readonly #uiStateStore = UiStateStore.get();

	update = $state.raw<Update | null>(null);
	isChecking = $state(false);
	isCheckedThisRun = $state(false);
	isInstalling = $state(false);

	constructor() {
		super();
		$effect(() => {
			if (!this.#uiStateStore.isLoaded) return;
			const checkedAt = untrack(() =>
				this.#uiStateStore.get(AppUpdateStore.checkedAtField)
			);
			if (unixNow() - checkedAt < CHECK_INTERVAL_SECONDS) return;
			untrack(() => void this.check().catch(logError));
		});
	}

	async check(): Promise<void> {
		this.isChecking = true;
		try {
			this.update = await check();
			this.isCheckedThisRun = true;
			await this.#uiStateStore.set(
				AppUpdateStore.checkedAtField,
				unixNow()
			);
		} finally {
			this.isChecking = false;
		}
	}

	async install(): Promise<void> {
		this.isInstalling = true;
		try {
			await this.update!.downloadAndInstall();
		} finally {
			this.isInstalling = false;
		}
	}
}
