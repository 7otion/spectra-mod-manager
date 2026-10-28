<script lang="ts">
	import TableIcon from '@lucide/svelte/icons/table';

	import RivalRelation from '@/components/rival-relation.svelte';
	import { Button } from '@/components/ui/button';

	import { t } from '@/lib/i18n';
	import type { Mod } from '@/lib/models';
	import { ConflictsStore, LibraryStore, LoadOrderStore } from '@/lib/store';

	import type { RecordSelection } from './conflicts-tree.svelte';

	type Props = {
		mod: Mod | null;
		rival: Mod | null;
		path: string | null;
		onrecord: (selection: RecordSelection) => void;
	};

	let { mod, rival, path, onrecord }: Props = $props();

	const conflictsStore = ConflictsStore.get();
	const libraryStore = LibraryStore.get();
	const loadOrderStore = LoadOrderStore.get();

	const numbers = $derived({
		mod: mod ? (loadOrderStore.slotsByModId[mod.id]?.number ?? null) : null,
		rival: rival
			? (loadOrderStore.slotsByModId[rival.id]?.number ?? null)
			: null,
	});
	const rivalLoads = $derived(
		numbers.mod !== null &&
			numbers.rival !== null &&
			numbers.rival > numbers.mod
	);
	const pairFiles = $derived(
		mod && rival ? conflictsStore.pairFiles(mod, rival) : null
	);
	const file = $derived(
		path
			? (pairFiles?.find((candidate) => candidate.path === path) ?? null)
			: null
	);
	const supersedingMod = $derived(
		file?.superseded_by
			? libraryStore.modById(file.superseded_by.mod_id)
			: null
	);

	$effect(() => {
		if (mod && rival && !conflictsStore.pairFiles(mod, rival))
			void conflictsStore.loadPairFiles(mod, rival);
	});
</script>

<div class="flex h-full min-h-0 flex-col gap-3 rounded-lg bg-card p-3">
	{#if mod && rival}
		<RivalRelation
			kind="files"
			{mod}
			{rival}
			side={rivalLoads ? 'loses' : 'beats'}
			count={pairFiles?.length ?? 0}
			onlocate={(located) => conflictsStore.locate(located)}
			class="flex-col items-stretch"
		/>
		{#if path}
			<div class="rounded-md bg-fill-1 px-3 py-2">
				<p class="font-mono text-xs break-all text-foreground">
					{path}
				</p>
				<p class="mt-1 text-xs text-muted-foreground">
					{t('conflictsPage.fileOwners', {
						winner: rivalLoads
							? rival.displayTitle
							: mod.displayTitle,
						loser: rivalLoads
							? mod.displayTitle
							: rival.displayTitle,
					})}
				</p>
				{#if file?.superseded_by && supersedingMod}
					{@const by = file.superseded_by}
					<p class="mt-2 text-xs text-status-warn">
						{t('loadOrder.conflicts.supersededBy', {
							mod: supersedingMod.displayTitle,
							table: by.table,
							key: by.key,
						})}
					</p>
					<Button
						variant="ghost"
						size="sm"
						class="mt-1"
						onclick={() =>
							onrecord({
								modId: supersedingMod.id,
								table: by.table,
								key: by.key,
								keyHash: by.key_hash,
							})}
					>
						<TableIcon />
						{t('conflictsPage.showRecord')}
					</Button>
				{/if}
			</div>
		{/if}
	{/if}
</div>
