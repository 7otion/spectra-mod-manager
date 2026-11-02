<script lang="ts">
	import { open } from '@tauri-apps/plugin-dialog';
	import DownloadIcon from '@lucide/svelte/icons/download';
	import XIcon from '@lucide/svelte/icons/x';

	import { Button } from '@/components/ui/button';
	import * as Card from '@/components/ui/card';
	import { Progress } from '@/components/ui/progress';
	import { gameUiFor } from '@/games/game-ui';

	import { formatDate, formatSize, t } from '@/lib/i18n';
	import { GamesStore, SchemasStore, SettingsStore } from '@/lib/store';
	import { fromUnix } from '@/lib/values';

	import SettingRow from './setting-row.svelte';

	const gamesStore = GamesStore.get();
	const schemasStore = SchemasStore.get();
	const settingsStore = SettingsStore.get();

	const editor = $derived(gamesStore.current!.editor);

	async function chooseEditor(
		editorId: string,
		current: string | null
	): Promise<void> {
		const path = await open({
			defaultPath: current ?? undefined,
			filters: [
				{
					name: t('settings.editor.fileFilter'),
					extensions: ['exe'],
				},
			],
		});
		if (path) await settingsStore.setEditorPath(editorId, path);
	}
</script>

<Card.Root>
	<Card.Header>
		<Card.Title>{gamesStore.current!.series}</Card.Title>
	</Card.Header>
	<Card.Content class="gap-0 p-0">
		{#if schemasStore.isSupported}
			<SettingRow
				title={t('settings.recordConflicts.title')}
				description={t(
					gameUiFor(gamesStore.current!.family).schemaHintKey
				)}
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
									fromUnix(
										schemasStore.installed.downloaded_at
									)
								),
								size: formatSize(
									schemasStore.installed.size_bytes
								),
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
		{/if}
		{#if editor}
			{@const path = settingsStore.editorPath(editor.id)}
			<SettingRow
				title={editor.name}
				description={t('settings.editor.description', {
					editor: editor.name,
				})}
			>
				<div class="flex min-w-0 items-center gap-2">
					{#if path}
						<code
							class="max-w-80 truncate rounded-sm bg-fill-1 px-2 py-1 font-mono text-xs text-foreground-2"
						>
							{path}
						</code>
						<Button
							variant="ghost"
							size="icon-sm"
							aria-label={t('settings.editor.clear', {
								editor: editor.name,
							})}
							onclick={() =>
								settingsStore.setEditorPath(editor.id, null)}
						>
							<XIcon />
						</Button>
					{:else}
						<span class="text-xs text-muted-foreground">
							{t('settings.editor.notSet')}
						</span>
					{/if}
					<Button
						variant="secondary"
						size="sm"
						onclick={() => chooseEditor(editor.id, path)}
					>
						{t('settings.editor.choose')}
					</Button>
				</div>
			</SettingRow>
		{/if}
	</Card.Content>
</Card.Root>
