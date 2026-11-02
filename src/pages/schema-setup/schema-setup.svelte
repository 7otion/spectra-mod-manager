<script lang="ts">
	import DownloadIcon from '@lucide/svelte/icons/download';

	import { Button } from '@/components/ui/button';
	import { Progress } from '@/components/ui/progress';
	import { gameUiFor } from '@/games/game-ui';

	import { t } from '@/lib/i18n';
	import { SchemasStore } from '@/lib/store';

	const schemasStore = SchemasStore.get();

	const progress = $derived(schemasStore.downloadProgress);

	function megabytes(bytes: number): number {
		return Math.round((bytes / 1024 / 1024) * 10) / 10;
	}
</script>

<main
	class="flex flex-1 flex-col items-center justify-center bg-background px-18"
>
	<div class="flex w-full max-w-2xl flex-col gap-6">
		<h1 class="font-blackletter text-[72px] leading-none">
			{t('schemaSetup.title')}
		</h1>
		<p class="text-lg leading-relaxed text-foreground-2">
			{t(gameUiFor(schemasStore.game?.family).schemaSetupKey, {
				game: schemasStore.game?.title ?? '',
			})}
		</p>

		{#if schemasStore.isInstalling}
			<div class="flex flex-col gap-2">
				<Progress value={schemasStore.downloadPercent} />
				<span class="text-cyan-200">
					{progress?.total
						? t('schemaSetup.downloading', {
								received: megabytes(progress.received),
								total: megabytes(progress.total),
							})
						: t('schemaSetup.checking')}
				</span>
			</div>
		{:else}
			<div class="flex items-center gap-3">
				<Button size="lg" onclick={() => schemasStore.install()}>
					<DownloadIcon />
					{t('schemaSetup.download')}
				</Button>
				<Button
					size="lg"
					variant="ghost"
					onclick={() => schemasStore.markOffered()}
				>
					{t('schemaSetup.notNow')}
				</Button>
			</div>
		{/if}
	</div>
</main>
