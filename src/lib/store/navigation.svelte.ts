import { goto } from '$app/navigation';
import { page } from '$app/state';
import { ConnectionStore } from '@7otion-tauri/orm';
import { untrack } from 'svelte';

import { navRoutes } from '@/lib/nav-routes';
import { UiStateStore } from '@/lib/store';
import { UiStateField } from '@/lib/ui-state-field';

export class NavigationStore extends ConnectionStore {
	private static readonly lastPageField = UiStateField.oneOf(
		'app.last_page',
		navRoutes.map((route) => route.path),
		'/library'
	);

	readonly #uiStateStore = UiStateStore.get();

	constructor() {
		super();
		$effect(() => {
			const path = page.url.pathname;
			if (!NavigationStore.lastPageField.is(path)) return;
			untrack(
				() =>
					void this.#uiStateStore.set(
						NavigationStore.lastPageField,
						path
					)
			);
		});
		$effect(() => {
			if (!this.#uiStateStore.isLoaded || page.url.pathname !== '/')
				return;
			const last = untrack(() =>
				this.#uiStateStore.get(NavigationStore.lastPageField)
			);
			void goto(last, { replaceState: true });
		});
	}
}
