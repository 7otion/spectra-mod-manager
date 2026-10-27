<script lang="ts">
	import { tick } from 'svelte';

	import * as Dialog from '@/components/ui/dialog';

	import { t } from '@/lib/i18n';
	import type { Mod } from '@/lib/models';
	import { NOTICE_CATEGORY_SPECS } from '@/lib/notices/categories';
	import { ConflictsStore, LoadOrderStore } from '@/lib/store';

	import ConflictsDialogBody from './conflicts-dialog-body.svelte';

	const conflictsStore = ConflictsStore.get();
	const loadOrderStore = LoadOrderStore.get();

	let isLocating = $state(false);

	const mod = $derived(conflictsStore.opened);
	const conflicts = $derived(mod ? conflictsStore.conflictsOf(mod) : null);

	function close(): void {
		conflictsStore.opened = null;
	}

	async function locate(other: Mod): Promise<void> {
		isLocating = true;
		close();
		await tick();
		try {
			await loadOrderStore.table?.locate(
				other.id,
				NOTICE_CATEGORY_SPECS.conflict.color
			);
		} finally {
			isLocating = false;
		}
	}
</script>

<Dialog.Root
	open={mod !== null}
	onOpenChange={(isOpen) => {
		if (!isOpen) close();
	}}
>
	<Dialog.Content
		class="flex h-[min(680px,calc(100vh-var(--h-titlebar)-2rem))] w-[960px] flex-col sm:max-w-[calc(100%-2rem)]"
		onCloseAutoFocus={(event) => {
			if (isLocating) event.preventDefault();
		}}
	>
		<Dialog.Header>
			<Dialog.Title class="flex items-baseline gap-3">
				{t('loadOrder.conflicts.title')}
				<span
					class="min-w-0 truncate text-sm font-normal text-muted-foreground"
				>
					{mod?.displayTitle}
				</span>
			</Dialog.Title>
			<Dialog.Description class="font-mono text-xs break-all">
				{mod?.folder}
			</Dialog.Description>
		</Dialog.Header>

		{#if mod && conflicts}
			{#key mod}
				<ConflictsDialogBody {mod} {conflicts} onlocate={locate} />
			{/key}
		{/if}
	</Dialog.Content>
</Dialog.Root>
