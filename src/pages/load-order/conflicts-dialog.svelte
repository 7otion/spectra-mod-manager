<script lang="ts">
	import { t } from '@/lib/i18n';
	import { ConflictsStore } from '@/lib/store';

	import ConflictsDialogBody from './conflicts-dialog-body.svelte';
	import ConflictsDialogShell from './conflicts-dialog-shell.svelte';

	const conflictsStore = ConflictsStore.get();
</script>

<ConflictsDialogShell
	kind="files"
	title={t('loadOrder.conflicts.title')}
	class="flex h-[min(680px,calc(100vh-var(--h-titlebar)-2rem))] w-[960px] flex-col sm:max-w-[calc(100%-2rem)]"
>
	{#snippet children(mod, locate)}
		{@const conflicts = conflictsStore.conflictsOf(mod, 'files')}
		{#if conflicts}
			{#key mod}
				<ConflictsDialogBody {mod} {conflicts} onlocate={locate} />
			{/key}
		{/if}
	{/snippet}
</ConflictsDialogShell>
