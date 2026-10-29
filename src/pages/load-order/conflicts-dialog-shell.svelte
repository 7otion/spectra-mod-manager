<script lang="ts">
	import type { Snippet } from 'svelte';

	import * as Dialog from '@/components/ui/dialog';

	import type { Mod } from '@/lib/models';
	import { ConflictsStore, GamesStore, type ConflictKind } from '@/lib/store';

	type Props = {
		kind: ConflictKind;
		title: string;
		class: string;
		children: Snippet<[Mod, (rival: Mod) => void]>;
	};

	let { kind, title, class: className, children }: Props = $props();

	const conflictsStore = ConflictsStore.get();
	const gamesStore = GamesStore.get();

	let isLocating = $state(false);

	const mod = $derived(
		conflictsStore.opened?.kind === kind ? conflictsStore.opened.mod : null
	);

	async function locate(rival: Mod): Promise<void> {
		isLocating = true;
		try {
			await conflictsStore.locate(rival);
		} finally {
			isLocating = false;
		}
	}
</script>

<Dialog.Root
	open={mod !== null}
	onOpenChange={(isOpen) => {
		if (!isOpen) conflictsStore.opened = null;
	}}
>
	<Dialog.Content
		class={className}
		onCloseAutoFocus={(event) => {
			if (isLocating) event.preventDefault();
		}}
	>
		<Dialog.Header>
			<Dialog.Title class="flex items-baseline gap-3">
				{title}
				<span
					class="min-w-0 truncate text-md font-normal text-orange-100 italic"
				>
					{mod?.displayTitle}
				</span>
			</Dialog.Title>
			<Dialog.Description class="font-mono text-xs break-all">
				{mod && gamesStore.folderPathOf(mod)}
			</Dialog.Description>
		</Dialog.Header>

		{#if mod}
			{@render children(mod, locate)}
		{/if}
	</Dialog.Content>
</Dialog.Root>
