<script lang="ts">
	import PowerIcon from '@lucide/svelte/icons/power';

	import * as AlertDialog from '@/components/ui/alert-dialog';
	import { Button } from '@/components/ui/button';

	import { t } from '@/lib/i18n';
	import { GamesStore, LaunchStore } from '@/lib/store';
	import { toastError } from '@/lib/utils';

	const gamesStore = GamesStore.get();
	const launchStore = LaunchStore.get();

	let isConfirmingQuit = $state(false);

	const elapsed = $derived(
		LaunchStore.formatElapsed(launchStore.elapsedSeconds)
	);

	async function forceQuit(): Promise<void> {
		try {
			await launchStore.forceQuit();
		} catch (error) {
			toastError(error);
		}
	}
</script>

<span class="flex items-center gap-1 self-center">
	<span
		class="inline-flex h-6.5 items-center gap-2 rounded-full px-3 font-engraved text-[12px] font-bold tracking-[0.16em] text-pink uppercase tabular-nums shadow-[inset_0_0_0_1.5px_var(--pink)]"
	>
		<span class="size-1.5 animate-pulse rounded-full bg-pink"></span>
		{t('header.game.running', { time: elapsed })}
	</span>
	<Button
		variant="ghost"
		size="sm"
		class="clickable-content"
		onclick={() => (isConfirmingQuit = true)}
	>
		<PowerIcon />
		{t('header.game.forceQuit')}
	</Button>
</span>

<AlertDialog.Root bind:open={isConfirmingQuit}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>
				{t('header.game.quitConfirm.title', {
					title: gamesStore.current?.title ?? '',
				})}
			</AlertDialog.Title>
			<AlertDialog.Description>
				{t('header.game.quitConfirm.description')}
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>{t('common.cancel')}</AlertDialog.Cancel>
			<AlertDialog.Action variant="destructive" onclick={forceQuit}>
				{t('header.game.quitConfirm.confirm')}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
