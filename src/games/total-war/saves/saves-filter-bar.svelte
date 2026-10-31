<script lang="ts">
	import ArrowDownUpIcon from '@lucide/svelte/icons/arrow-down-up';
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import FunnelIcon from '@lucide/svelte/icons/funnel';
	import SearchIcon from '@lucide/svelte/icons/search';

	import * as DropdownMenu from '@/components/ui/dropdown-menu';
	import * as InputGroup from '@/components/ui/input-group';
	import { toggleVariants } from '@/components/ui/toggle';

	import { t } from '@/lib/i18n';
	import {
		SAVE_FILTERS,
		SAVE_SORTS,
		SavesStore,
		type SaveFilter,
		type SaveSort,
	} from '@/lib/store';
	import { cn } from '@/lib/utils';

	import { TotalWarSavesStore } from './total-war-saves-store.svelte';

	type Props = {
		searchInput: HTMLInputElement | null;
	};

	let { searchInput = $bindable() }: Props = $props();

	const savesStore = SavesStore.get();
	const totalWarSavesStore = TotalWarSavesStore.get();

	const chipClasses = cn(
		toggleVariants({ variant: 'filter', size: 'lg' }),
		'h-row-regular'
	);
	const ANY = '';

	const factionValue = $derived(
		totalWarSavesStore.factionFilter
			? `${totalWarSavesStore.factionFilter.kind}:${totalWarSavesStore.factionFilter.value}`
			: ANY
	);

	function setFaction(value: string): void {
		if (value === ANY) {
			totalWarSavesStore.factionFilter = null;
			return;
		}
		const [kind, ...rest] = value.split(':');
		totalWarSavesStore.factionFilter = {
			kind: kind as 'faction' | 'race',
			value: rest.join(':'),
		};
	}
</script>

<div class="flex flex-1 items-center gap-2">
	<InputGroup.Root class="w-[300px]">
		<InputGroup.Addon><SearchIcon /></InputGroup.Addon>
		<InputGroup.Input
			type="search"
			placeholder={t('saves.searchCampaigns')}
			aria-label={t('saves.searchCampaigns')}
			bind:ref={searchInput}
			bind:value={totalWarSavesStore.search}
		/>
	</InputGroup.Root>

	<DropdownMenu.Root>
		<DropdownMenu.Trigger class={chipClasses}>
			<FunnelIcon />
			{t(`saves.filters.${savesStore.filter}`)}
			<ChevronDownIcon />
		</DropdownMenu.Trigger>
		<DropdownMenu.Content align="start" class="min-w-52">
			<DropdownMenu.RadioGroup
				value={savesStore.filter}
				onValueChange={(value) =>
					(savesStore.filter = value as SaveFilter)}
			>
				{#each SAVE_FILTERS as filter (filter)}
					<DropdownMenu.RadioItem value={filter}>
						{t(`saves.filters.${filter}`)}
					</DropdownMenu.RadioItem>
				{/each}
			</DropdownMenu.RadioGroup>
		</DropdownMenu.Content>
	</DropdownMenu.Root>

	<DropdownMenu.Root>
		<DropdownMenu.Trigger class={chipClasses}>
			{totalWarSavesStore.factionFilter?.value ??
				t('saves.factionOrRace')}
			<ChevronDownIcon />
		</DropdownMenu.Trigger>
		<DropdownMenu.Content align="start" class="max-h-96 min-w-56">
			<DropdownMenu.RadioGroup
				value={factionValue}
				onValueChange={setFaction}
			>
				<DropdownMenu.RadioItem value={ANY}>
					{t('saves.anyFaction')}
				</DropdownMenu.RadioItem>
				{#if totalWarSavesStore.factions.length}
					<DropdownMenu.Separator />
					<DropdownMenu.Label
						>{t('saves.factionsHeading')}</DropdownMenu.Label
					>
					{#each totalWarSavesStore.factions as faction (faction)}
						<DropdownMenu.RadioItem value="faction:{faction}">
							{faction}
						</DropdownMenu.RadioItem>
					{/each}
				{/if}
				{#if totalWarSavesStore.races.length}
					<DropdownMenu.Separator />
					<DropdownMenu.Label
						>{t('saves.racesHeading')}</DropdownMenu.Label
					>
					{#each totalWarSavesStore.races as race (race)}
						<DropdownMenu.RadioItem value="race:{race}">
							{race}
						</DropdownMenu.RadioItem>
					{/each}
				{/if}
			</DropdownMenu.RadioGroup>
		</DropdownMenu.Content>
	</DropdownMenu.Root>

	<DropdownMenu.Root>
		<DropdownMenu.Trigger class={chipClasses}>
			<ArrowDownUpIcon />
			{t(`saves.sort.${savesStore.sort}`)}
			<ChevronDownIcon />
		</DropdownMenu.Trigger>
		<DropdownMenu.Content align="start" class="min-w-44">
			<DropdownMenu.RadioGroup
				value={savesStore.sort}
				onValueChange={(value) => (savesStore.sort = value as SaveSort)}
			>
				{#each SAVE_SORTS as sort (sort)}
					<DropdownMenu.RadioItem value={sort}>
						{t(`saves.sort.${sort}`)}
					</DropdownMenu.RadioItem>
				{/each}
			</DropdownMenu.RadioGroup>
		</DropdownMenu.Content>
	</DropdownMenu.Root>
</div>
