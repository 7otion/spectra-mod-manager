<script lang="ts">
	import DownloadIcon from '@lucide/svelte/icons/download';
	import RefreshCwIcon from '@lucide/svelte/icons/refresh-cw';

	import { Button } from '@/components/ui/button';
	import { Progress } from '@/components/ui/progress';

	import { t } from '@/lib/i18n';
	import { S7forgeStore } from '@/lib/store';

	const s7forgeStore = S7forgeStore.get();

	const progress = $derived(s7forgeStore.downloadProgress);
	const startError = $derived(s7forgeStore.startError);

	function megabytes(bytes: number): number {
		return Math.round((bytes / 1024 / 1024) * 10) / 10;
	}
</script>

<main
	class="flex flex-1 flex-col items-center justify-center bg-background px-18"
>
	<div class="flex w-full max-w-2xl flex-col gap-6">
		<h1 class="font-blackletter text-[72px] leading-none">
			{t(startError ? 's7forgeSetup.failedTitle' : 's7forgeSetup.title')}
		</h1>
		<p class="text-lg leading-relaxed text-foreground-2">
			{t(
				startError
					? 's7forgeSetup.failedDescription'
					: 's7forgeSetup.description'
			)}
		</p>
		{#if startError}
			<p
				class="rounded-md bg-fill-1 px-3 py-2 font-mono text-sm break-all text-status-missing"
			>
				{startError}
			</p>
		{/if}

		{#if s7forgeStore.isInstalling}
			<div class="flex flex-col gap-2">
				<Progress value={s7forgeStore.downloadPercent} />
				<span class="text-cyan-200">
					{progress
						? t('s7forgeSetup.downloading', {
								received: megabytes(progress.received),
								total: megabytes(progress.total),
							})
						: t('s7forgeSetup.finding')}
				</span>
			</div>
		{:else}
			<div class="flex items-center gap-3">
				{#if startError}
					<Button
						size="lg"
						disabled={s7forgeStore.isRechecking}
						onclick={() => s7forgeStore.recheck()}
					>
						<RefreshCwIcon
							class={s7forgeStore.isRechecking
								? 'animate-spin'
								: ''}
						/>
						{t('s7forgeSetup.retry')}
					</Button>
					<Button
						size="lg"
						variant="ghost"
						onclick={() => s7forgeStore.install()}
					>
						<DownloadIcon />
						{t('s7forgeSetup.downloadAgain')}
					</Button>
				{:else}
					<Button size="lg" onclick={() => s7forgeStore.install()}>
						<DownloadIcon />
						{t('s7forgeSetup.download')}
					</Button>
				{/if}
			</div>
		{/if}
	</div>
</main>
