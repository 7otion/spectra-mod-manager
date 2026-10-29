<script lang="ts">
	import DownloadIcon from '@lucide/svelte/icons/download';
	import XIcon from '@lucide/svelte/icons/x';

	import { Button } from '@/components/ui/button';
	import * as Card from '@/components/ui/card';
	import { Progress } from '@/components/ui/progress';

	import { formatDate, formatSize, t } from '@/lib/i18n';
	import { GamesStore, SchemasStore } from '@/lib/store';
	import { fromUnix } from '@/lib/values';

	import SettingRow from './setting-row.svelte';

	const gamesStore = GamesStore.get();
	const schemasStore = SchemasStore.get();
</script>

<Card.Root>
	<Card.Header>
		<Card.Title>{gamesStore.current!.series}</Card.Title>
	</Card.Header>
	<Card.Content class="gap-0 p-0">
		<SettingRow
			title={t('settings.recordConflicts.title')}
			description={t('settings.recordConflicts.description')}
			descriptionClass="text-sm text-orange-100"
			isStacked
		>
			<div class="flex items-center gap-3">
				{#if schemasStore.isInstalling}
					<Progress
						value={schemasStore.downloadPercent}
						class="w-32"
					/>
					<span
						class="text-xs whitespace-nowrap text-muted-foreground"
					>
						{t('settings.recordConflicts.updating')}
					</span>
				{:else if schemasStore.installed}
					<span
						class="text-xs whitespace-nowrap text-muted-foreground"
					>
						{t('settings.recordConflicts.downloaded', {
							date: formatDate(
								fromUnix(schemasStore.installed.downloaded_at)
							),
							size: formatSize(schemasStore.installed.size_bytes),
						})}
					</span>
					{#if schemasStore.hasUpdate}
						<Button
							variant="secondary"
							size="sm"
							onclick={() => schemasStore.install()}
						>
							<DownloadIcon />
							{t('settings.recordConflicts.update')}
						</Button>
					{:else}
						<Button
							variant="ghost"
							size="sm"
							disabled={schemasStore.isChecking}
							onclick={() => schemasStore.checkUpdate(true)}
						>
							{t('settings.recordConflicts.check')}
						</Button>
					{/if}
					<Button
						variant="ghost"
						size="icon-sm"
						aria-label={t('settings.recordConflicts.remove')}
						onclick={() => schemasStore.remove()}
					>
						<XIcon />
					</Button>
				{:else}
					<Button
						variant="secondary"
						size="sm"
						onclick={() => schemasStore.install()}
					>
						<DownloadIcon />
						{t('settings.recordConflicts.download')}
					</Button>
				{/if}
			</div>
		</SettingRow>
	</Card.Content>
</Card.Root>
