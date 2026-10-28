<script lang="ts">
	import { t } from '@/lib/i18n';
	import { ConflictsStore } from '@/lib/store';

	import ConflictsDialogShell from './conflicts-dialog-shell.svelte';
	import RecordConflictsDialogBody from './record-conflicts-dialog-body.svelte';

	const conflictsStore = ConflictsStore.get();
</script>

<ConflictsDialogShell
	kind="records"
	title={t('loadOrder.records.title')}
	class="flex h-[min(680px,calc(100vh-var(--h-titlebar)-2rem))] w-[960px] flex-col sm:max-w-[calc(100%-2rem)]"
>
	{#snippet children(mod, locate)}
		{@const conflicts = conflictsStore.conflictsOf(mod, 'records')}
		{#if conflicts}
			{#key mod}
				<RecordConflictsDialogBody
					{mod}
					{conflicts}
					onlocate={locate}
				/>
			{/key}
		{/if}
	{/snippet}
</ConflictsDialogShell>
