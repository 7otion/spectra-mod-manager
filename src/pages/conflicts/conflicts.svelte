<script lang="ts">
	import { page } from '$app/state';
	import ChevronsDownUpIcon from '@lucide/svelte/icons/chevrons-down-up';
	import FilesIcon from '@lucide/svelte/icons/files';
	import InfoIcon from '@lucide/svelte/icons/info';
	import SearchIcon from '@lucide/svelte/icons/search';
	import TableIcon from '@lucide/svelte/icons/table';

	import { Button } from '@/components/ui/button';
	import * as InputGroup from '@/components/ui/input-group';
	import * as Resizable from '@/components/ui/resizable';
	import { Spinner } from '@/components/ui/spinner';
	import * as Tabs from '@/components/ui/tabs';
	import * as Tooltip from '@/components/ui/tooltip';

	import { enrichmentLabel } from '@/shell/header/enrichment-label';

	import { t } from '@/lib/i18n';
	import type { Mod } from '@/lib/models';
	import {
		ConflictsStore,
		LibraryScanStore,
		LibraryStore,
		LoadOrderStore,
		type ConflictKind,
	} from '@/lib/store';

	import ConflictsTree, {
		type FileSelection,
		type RecordSelection,
	} from './conflicts-tree.svelte';
	import FileDetail from './file-detail.svelte';
	import RecordGrid from './record-grid.svelte';

	const TABS: ConflictKind[] = ['records', 'files'];
	const FILTER_DEBOUNCE_MS = 150;

	const conflictsStore = ConflictsStore.get();
	const libraryStore = LibraryStore.get();
	const loadOrderStore = LoadOrderStore.get();
	const scanStore = LibraryScanStore.get();

	const initialTab = page.url.searchParams.get('tab');
	const modParam = Number(page.url.searchParams.get('mod'));
	const initialModId =
		Number.isInteger(modParam) && modParam > 0 ? modParam : null;

	let tab = $state<ConflictKind>(
		initialTab === 'files' ? 'files' : 'records'
	);
	let filter = $state('');
	let treeFilter = $state('');
	let record = $state.raw<RecordSelection | null>(null);
	let file = $state.raw<FileSelection | null>(null);
	let selectedFocus = $state.raw<Mod | null>(null);
	let tree = $state<ConflictsTree | null>(null);

	const focusMod = $derived(
		selectedFocus ??
			(initialModId === null ? null : libraryStore.modById(initialModId))
	);
	const loadingText = $derived.by(() => {
		const enrichment = scanStore.enrichment;
		if (enrichment?.step === 'index' || enrichment?.step === 'hash')
			return enrichmentLabel(enrichment);
		return t(
			scanStore.isScanning
				? 'conflictsPage.loading.scan'
				: 'conflictsPage.loading.conflicts'
		);
	});
	const profileName = $derived(loadOrderStore.profile?.name ?? '');

	$effect(() => {
		const value = filter;
		const timer = setTimeout(
			() => (treeFilter = value),
			FILTER_DEBOUNCE_MS
		);
		return () => clearTimeout(timer);
	});

	function showRecord(selection: RecordSelection): void {
		tab = 'records';
		file = null;
		selectedFocus = libraryStore.modById(selection.modId);
		record = selection;
	}

	function modOf(id: number | null): Mod | null {
		return id === null ? null : libraryStore.modById(id);
	}
</script>

<div class="flex min-h-0 flex-1 flex-col">
	<div class="flex items-center gap-3 px-9 pt-5 pb-3">
		<h1
			class="font-macondo text-xl tracking-[0.2em] text-pink/90 uppercase"
		>
			{t('conflictsPage.title')}
		</h1>
		<Tooltip.Root>
			<Tooltip.Trigger>
				{#snippet child({ props })}
					<span
						{...props}
						class="grid size-5 cursor-help place-items-center rounded-full text-status-warn"
						aria-label={t(`conflictsPage.rule.${tab}`)}
					>
						<InfoIcon class="size-4" />
					</span>
				{/snippet}
			</Tooltip.Trigger>
			<Tooltip.Content side="bottom" class="max-w-sm">
				{t(`conflictsPage.rule.${tab}`)}
			</Tooltip.Content>
		</Tooltip.Root>
		<span class="text-sm text-muted-foreground">{profileName}</span>
		<Tabs.Root
			value={tab}
			class="ml-4"
			onValueChange={(value) => {
				tab = (value as ConflictKind) || tab;
				record = null;
				file = null;
			}}
		>
			<Tabs.List variant="default" aria-label={t('conflictsPage.kind')}>
				{#each TABS as kind (kind)}
					<Tabs.Trigger value={kind}>
						{#if kind === 'records'}
							<TableIcon />
						{:else}
							<FilesIcon />
						{/if}
						{t(`conflictsPage.tabs.${kind}`)}
					</Tabs.Trigger>
				{/each}
			</Tabs.List>
		</Tabs.Root>
		<Button
			variant="ghost"
			size="sm"
			class="ml-auto"
			onclick={() => tree?.collapseAll()}
		>
			<ChevronsDownUpIcon />
			{t('conflictsPage.collapseAll')}
		</Button>
		<InputGroup.Root class="w-72">
			<InputGroup.Addon><SearchIcon /></InputGroup.Addon>
			<InputGroup.Input
				type="search"
				placeholder={t('conflictsPage.filter')}
				aria-label={t('conflictsPage.filter')}
				bind:value={filter}
			/>
		</InputGroup.Root>
	</div>
	{#if !conflictsStore.isLoaded}
		<div
			class="flex min-h-0 flex-1 flex-col items-center justify-center gap-3 px-6 pb-6 text-sm text-muted-foreground"
		>
			<Spinner class="size-6" />
			{loadingText}
		</div>
	{:else}
		<Resizable.PaneGroup
			direction="horizontal"
			class="min-h-0 flex-1 px-6 pb-6"
		>
			<Resizable.Pane defaultSize={38} minSize={24}>
				<ConflictsTree
					bind:this={tree}
					{tab}
					filter={treeFilter}
					{focusMod}
					selectedRecord={record}
					selectedFile={file}
					onrecord={(selection) => (record = selection)}
					onfile={(selection) => (file = selection)}
				/>
			</Resizable.Pane>
			<Resizable.Handle withHandle class="mx-2" />
			<Resizable.Pane minSize={30}>
				{#if tab === 'records'}
					{#if record}
						{#key `${record.table}:${record.keyHash}`}
							<RecordGrid
								table={record.table}
								keyText={record.key}
								keyHash={record.keyHash}
								activeModId={record.modId}
							/>
						{/key}
					{:else}
						<p
							class="flex h-full items-center justify-center rounded-lg bg-card px-6 text-center text-sm text-muted-foreground"
						>
							{t('conflictsPage.pickRecord')}
						</p>
					{/if}
				{:else if file}
					<FileDetail
						mod={modOf(file.modId)}
						rival={modOf(file.rivalId)}
						path={file.path}
						onrecord={showRecord}
					/>
				{:else}
					<p
						class="flex h-full items-center justify-center rounded-lg bg-card px-6 text-center text-sm text-muted-foreground"
					>
						{t('conflictsPage.pickFile')}
					</p>
				{/if}
			</Resizable.Pane>
		</Resizable.PaneGroup>
	{/if}
</div>
