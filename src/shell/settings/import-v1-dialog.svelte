<script lang="ts">
	import { invoke } from '@tauri-apps/api/core';
	import { listen } from '@tauri-apps/api/event';
	import { untrack } from 'svelte';
	import CheckIcon from '@lucide/svelte/icons/check';
	import FolderOpenIcon from '@lucide/svelte/icons/folder-open';
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';

	import * as AlertDialog from '@/components/ui/alert-dialog';
	import { Button } from '@/components/ui/button';
	import { Checkbox } from '@/components/ui/checkbox';
	import * as Dialog from '@/components/ui/dialog';
	import { Spinner } from '@/components/ui/spinner';
	import * as ToggleGroup from '@/components/ui/toggle-group';

	import { formatSize, t } from '@/lib/i18n';
	import type { MessageKey } from '@/lib/i18n/message-key';
	import { AppStore, GamesStore, SettingsStore } from '@/lib/store';
	import { cn, unixNow } from '@/lib/utils';

	import type { InstallProgress } from '../header/mod-install.svelte';
	import { V1Import, type V1Step, type V1Transfer } from './v1-import.svelte';

	const STEPS: V1Step[] = ['source', 'preview', 'importing', 'summary'];
	const STEP_KEYS: Record<V1Step, MessageKey> = {
		source: 'settings.import.v1.steps.source',
		preview: 'settings.import.v1.steps.preview',
		importing: 'settings.import.v1.steps.import',
		summary: 'settings.import.v1.steps.summary',
	};
	const TRANSFERS: V1Transfer[] = ['copy', 'move'];
	const SUMMARY_ITEMS = [
		'profiles',
		'entries',
		'separators',
		'localMods',
		'customTitles',
		'tags',
	] as const;

	const appStore = AppStore.get();
	const gamesStore = GamesStore.get();
	const settingsStore = SettingsStore.get();
	const importer = new V1Import();

	let isConfirming = $state(false);

	const isOpen = $derived(appStore.isImportingV1);
	const stepIndex = $derived(STEPS.indexOf(importer.step));
	const preview = $derived(importer.preview);
	const summary = $derived(importer.summary);
	const phaseText = $derived.by(() => {
		switch (importer.phase) {
			case 'mods':
				return importer.local
					? t('settings.import.v1.phaseMods', importer.local)
					: '';
			case 'scan':
				return t('settings.import.v1.phaseScan');
			case 'database':
				return t('settings.import.v1.phaseDatabase');
			default:
				return '';
		}
	});

	$effect(() => {
		if (!isOpen) return;
		untrack(() => void onOpen(appStore.v1Folder));
	});

	$effect(() => {
		const settings = settingsStore.current;
		if (!settings || settings.v1_import_offered_at !== null) return;
		untrack(() => void offer());
	});

	$effect(() => {
		const unlisten = listen<InstallProgress>(
			'install-progress',
			(event) => (importer.progress = event.payload)
		);
		return () => void unlisten.then((off) => off());
	});

	async function onOpen(folder: string | null): Promise<void> {
		appStore.v1Folder = null;
		if (folder) {
			importer.folder = folder;
			await importer.load();
			return;
		}
		await importer.locate();
		if (importer.folder) await importer.load();
	}

	async function offer(): Promise<void> {
		const folder = await invoke<string | null>('find_v1_data').catch(
			() => null
		);
		if (!folder) return;
		await settingsStore.current!.update({
			v1_import_offered_at: unixNow(),
		});
		appStore.openImportV1(folder);
	}

	function close(): void {
		if (importer.step === 'importing') return;
		appStore.isImportingV1 = false;
		importer.reset();
	}

	async function run(): Promise<void> {
		isConfirming = false;
		await importer.run();
	}

	function progressText(progress: InstallProgress): string {
		if (progress.step !== 'copying' || !progress.total_bytes) return '';
		return `${formatSize(progress.done)} / ${formatSize(progress.total_bytes)}`;
	}
</script>

{#snippet item(labelKey: MessageKey, value: string | number)}
	<div
		class="flex h-9 items-center gap-3 border-b px-3 text-md last:border-b-0"
	>
		<span class="flex-1">{t(labelKey)}</span>
		<span class="font-mono text-sm text-foreground-2">{value}</span>
	</div>
{/snippet}

<Dialog.Root
	open={isOpen}
	onOpenChange={(open) => {
		if (!open) close();
	}}
>
	<Dialog.Content class="gap-5 sm:max-w-[640px]">
		<Dialog.Header>
			<p class="mb-3 flex gap-4 text-md">
				{#each STEPS as step, index (step)}
					<span
						class={cn(
							'flex items-center gap-1.5',
							index === stepIndex
								? 'font-semibold text-foreground'
								: 'text-muted-foreground'
						)}
					>
						<span
							class={cn(
								'grid size-5 place-items-center rounded-full text-xs',
								index < stepIndex
									? 'bg-status-ok/20 text-status-ok'
									: index === stepIndex
										? 'bg-pink text-pink-ink'
										: 'bg-fill-2'
							)}
						>
							{#if index < stepIndex}
								<CheckIcon class="size-3.5" />
							{:else}
								{index + 1}
							{/if}
						</span>
						{t(STEP_KEYS[step])}
					</span>
				{/each}
			</p>
			<Dialog.Title>
				{importer.step === 'summary'
					? t('settings.import.v1.done')
					: t('settings.import.v1.title')}
			</Dialog.Title>
			<Dialog.Description>
				{t('settings.import.v1.forGame', {
					game: gamesStore.current?.title ?? '',
				})}
			</Dialog.Description>
		</Dialog.Header>

		{#if importer.step === 'source'}
			<div class="flex flex-col gap-3">
				{#if importer.isLocating || importer.isLoading}
					<p
						class="flex items-center gap-2 text-md text-muted-foreground"
					>
						<Spinner />
						{t('settings.import.v1.loading')}
					</p>
				{:else if importer.folder}
					<p class="text-md font-semibold">
						{t('settings.import.v1.found')}
					</p>
					<p class="truncate font-mono text-sm text-muted-foreground">
						{importer.folder}
					</p>
				{:else}
					<p class="text-md text-muted-foreground">
						{t('settings.import.v1.notFound')}
					</p>
				{/if}
				{#if importer.error}
					<p class="text-sm text-status-missing">{importer.error}</p>
				{/if}
			</div>
			<Dialog.Footer>
				<Button
					variant="secondary"
					disabled={importer.isLoading}
					onclick={() => importer.pickFolder()}
				>
					<FolderOpenIcon />
					{t('settings.import.v1.otherFolder')}
				</Button>
				{#if importer.folder && importer.error}
					<Button onclick={() => importer.load()}>
						{t('common.retry')}
					</Button>
				{/if}
			</Dialog.Footer>
		{:else if importer.step === 'preview' && preview}
			<div class="flex flex-col gap-4">
				<div class="rounded-lg bg-card">
					<div class="border-b px-3 py-2 text-sm font-semibold">
						{t('settings.import.v1.whatToImport')}
					</div>
					{@render item(
						'settings.import.v1.items.profiles',
						preview.profiles.length
					)}
					{@render item(
						'settings.import.v1.items.separators',
						preview.separators
					)}
					{@render item(
						'settings.import.v1.items.localMods',
						t('settings.import.v1.localModsHint', {
							count: preview.localMods,
							size: formatSize(preview.localBytes),
						})
					)}
					{@render item(
						'settings.import.v1.items.customTitles',
						preview.customTitles
					)}
					{@render item(
						'settings.import.v1.items.tags',
						preview.tags
					)}
					{#if preview.hasNexusKey}
						{@render item('settings.import.v1.items.nexus', 1)}
					{/if}
				</div>

				{#each preview.profiles.filter((profile) => profile.name !== profile.finalName) as profile (profile.name)}
					<p class="text-sm text-muted-foreground">
						{t('settings.import.v1.renamed', profile)}
					</p>
				{/each}

				<label class="flex items-start gap-3 text-md">
					<Checkbox
						bind:checked={importer.includeOff}
						class="mt-0.5"
					/>
					<span class="flex flex-col gap-0.5">
						{t('settings.import.v1.includeOff')}
						<span class="text-sm text-muted-foreground">
							{t('settings.import.v1.includeOffHint')}
						</span>
					</span>
				</label>

				{#if preview.localMods}
					<div class="flex flex-col gap-2">
						<span class="text-sm font-semibold">
							{t('settings.import.v1.items.localMods')}
						</span>
						<ToggleGroup.Root
							type="single"
							aria-label={t('settings.import.v1.items.localMods')}
							bind:value={
								() => importer.transfer,
								(value) =>
									value &&
									(importer.transfer = value as V1Transfer)
							}
						>
							{#each TRANSFERS as transfer (transfer)}
								<ToggleGroup.Item value={transfer} class="h-8">
									{t(`settings.import.v1.${transfer}`)}
								</ToggleGroup.Item>
							{/each}
						</ToggleGroup.Root>
						<p class="text-sm text-muted-foreground">
							{t('settings.import.v1.transferHint')}
						</p>
					</div>
				{/if}

				<p class="flex items-start gap-2 text-sm text-muted-foreground">
					<TriangleAlertIcon
						class="mt-0.5 size-4 shrink-0 text-status-update"
					/>
					{t('settings.import.v1.missingWarning')}
				</p>
				{#if importer.error}
					<p class="text-sm text-status-missing">{importer.error}</p>
				{/if}
			</div>
			<Dialog.Footer>
				<Button variant="secondary" onclick={() => importer.reset()}>
					{t('common.back')}
				</Button>
				<Button onclick={() => (isConfirming = true)}>
					{t('settings.import.v1.confirm')}
				</Button>
			</Dialog.Footer>
		{:else if importer.step === 'importing'}
			<div class="flex flex-col gap-2 py-2">
				<p class="flex items-center gap-2 text-md">
					<Spinner />
					{t('settings.import.v1.importing')}
				</p>
				<p class="text-sm text-muted-foreground">{phaseText}</p>
				{#if importer.phase === 'mods' && importer.progress}
					<p class="font-mono text-xs text-muted-foreground">
						{progressText(importer.progress)}
					</p>
				{/if}
			</div>
		{:else if importer.step === 'summary' && summary}
			<div class="flex flex-col gap-4">
				<ul class="flex flex-col gap-1 text-md">
					{#each SUMMARY_ITEMS as key (key)}
						<li>
							{t(`settings.import.v1.summaryItems.${key}`, {
								count: summary[key],
							})}
						</li>
					{/each}
					{#if summary.nexus === 'imported'}
						<li>{t('settings.import.v1.nexusImported')}</li>
					{:else if summary.nexus === 'invalid'}
						<li class="text-status-missing">
							{t('settings.import.v1.nexusInvalid')}
						</li>
					{/if}
				</ul>
				{#if summary.notFound.length}
					<div class="flex flex-col gap-1.5">
						<p class="text-sm font-semibold">
							{t('settings.import.v1.notFoundTitle')}
						</p>
						<p class="text-sm text-muted-foreground">
							{t('settings.import.v1.notFoundHint')}
						</p>
						<ul class="max-h-48 overflow-y-auto rounded-lg bg-card">
							{#each summary.notFound as missing (missing.id)}
								<li
									class="flex h-8 items-center gap-3 border-b px-3 text-sm last:border-b-0"
								>
									<span class="min-w-0 flex-1 truncate">
										{missing.title || missing.id}
									</span>
									<span class="text-xs text-muted-foreground">
										{t(`library.sources.${missing.kind}`)}
									</span>
								</li>
							{/each}
						</ul>
					</div>
				{/if}
				{#if summary.failedMods.length}
					<div class="flex flex-col gap-1.5">
						<p class="text-sm font-semibold">
							{t('settings.import.v1.failedTitle')}
						</p>
						<ul class="rounded-lg bg-card">
							{#each summary.failedMods as name (name)}
								<li
									class="flex h-8 items-center border-b px-3 text-sm last:border-b-0"
								>
									{name}
								</li>
							{/each}
						</ul>
					</div>
				{/if}
			</div>
			<Dialog.Footer>
				<Button onclick={close}>{t('common.done')}</Button>
			</Dialog.Footer>
		{/if}
	</Dialog.Content>
</Dialog.Root>

<AlertDialog.Root bind:open={isConfirming}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>
				{t('settings.import.v1.confirmTitle')}
			</AlertDialog.Title>
			<AlertDialog.Description>
				{t('settings.import.v1.confirmDescription')}
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>{t('common.cancel')}</AlertDialog.Cancel>
			<AlertDialog.Action onclick={run}>
				{t('settings.import.v1.confirm')}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
