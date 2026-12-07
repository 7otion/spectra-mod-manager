<script lang="ts">
	import * as AlertDialog from '@/components/ui/alert-dialog';
	import { Spinner } from '@/components/ui/spinner';

	import { t } from '@/lib/i18n';
	import type { Mod } from '@/lib/models';
	import { LibraryStore, type RemoveStep } from '@/lib/store';

	type Props = {
		open: boolean;
		mods: readonly Mod[];
		onremoved?: () => void;
	};

	let { open = $bindable(false), mods, onremoved }: Props = $props();

	const libraryStore = LibraryStore.get();

	const steamCount = $derived(
		mods.filter((mod) => !mod.isMissing && mod.source === 'steam').length
	);
	const localCount = $derived(
		mods.filter((mod) => !mod.isMissing && mod.source !== 'steam').length
	);
	const missingCount = $derived(mods.filter((mod) => mod.isMissing).length);
	const kind = $derived.by(() => {
		if (!steamCount) return 'remove';
		if (!localCount && !missingCount) return 'unsubscribe';
		return 'mixed';
	});
	const filesKind = $derived.by(() => {
		if (!steamCount) return 'remove';
		if (!localCount) return 'unsubscribe';
		return 'mixed';
	});

	let step = $state<RemoveStep | null>(null);

	async function remove(): Promise<void> {
		if (step) return;
		try {
			await libraryStore.remove(mods, (next) => (step = next));
			open = false;
			onremoved?.();
		} finally {
			step = null;
		}
	}
</script>

<AlertDialog.Root bind:open>
	<AlertDialog.Content escapeKeydownBehavior={step ? 'ignore' : 'close'}>
		<AlertDialog.Header>
			<AlertDialog.Title>
				{t(`library.remove.title.${kind}`, { count: mods.length })}
			</AlertDialog.Title>
			<AlertDialog.Description>
				<ul class="flex list-disc flex-col gap-1 pl-4">
					{#if steamCount}
						<li>
							{t('library.remove.steam', { count: steamCount })}
						</li>
					{/if}
					{#if localCount}
						<li>
							{t('library.remove.local', { count: localCount })}
						</li>
					{/if}
					{#if missingCount}
						<li>
							{t('library.remove.missing', {
								count: missingCount,
							})}
						</li>
					{/if}
				</ul>
			</AlertDialog.Description>
		</AlertDialog.Header>
		{#if step}
			<p
				class="flex items-center gap-2 text-md text-muted-foreground"
				role="status"
			>
				<Spinner />
				{step === 'files'
					? t(`library.remove.progress.${filesKind}`, {
							count: steamCount + localCount,
						})
					: t('library.remove.progress.library')}
			</p>
		{/if}
		<AlertDialog.Footer>
			<AlertDialog.Cancel disabled={step !== null}>
				{t('common.cancel')}
			</AlertDialog.Cancel>
			<AlertDialog.Action
				variant="destructive"
				disabled={step !== null}
				onclick={remove}
			>
				{t(`library.remove.confirm.${kind}`)}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
