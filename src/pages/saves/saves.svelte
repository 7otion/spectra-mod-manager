<script lang="ts">
	import ArrowDownUpIcon from '@lucide/svelte/icons/arrow-down-up';
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import SaveIcon from '@lucide/svelte/icons/save';
	import SearchIcon from '@lucide/svelte/icons/search';

	import SaveVerdict from '@/components/save-verdict.svelte';
	import * as DropdownMenu from '@/components/ui/dropdown-menu';
	import * as InputGroup from '@/components/ui/input-group';
	import { Kbd } from '@/components/ui/kbd';
	import { toggleVariants } from '@/components/ui/toggle';

	import { formatDate, formatSize, t } from '@/lib/i18n';
	import Message from '@/lib/i18n/message.svelte';
	import type { Save } from '@/lib/models';
	import {
		LaunchStore,
		ProfilesStore,
		SAVE_SORTS,
		SavesStore,
	} from '@/lib/store';

	import SaveDetails from './save-details.svelte';

	const launchStore = LaunchStore.get();
	const profilesStore = ProfilesStore.get();
	const savesStore = SavesStore.get();

	const chipClasses = toggleVariants({ variant: 'filter', size: 'sm' });

	let search = $state('');
	let searchInput = $state<HTMLInputElement | null>(null);

	const query = $derived(search.trim().toLowerCase());
	const rows = $derived(
		savesStore.shown.filter(
			(save) => !query || save.file_name.toLowerCase().includes(query)
		)
	);
	const profileName = $derived(profilesStore.active?.name ?? '');

	function verdictText(save: Save): string {
		const compatibility = savesStore.compatibilityOf(save);
		switch (compatibility?.verdict) {
			case 'ok':
				return t('saves.compat.ok');
			case 'order':
				return t('saves.compat.order');
			case 'bad':
				return t('saves.compat.bad', {
					count: compatibility.changeCount,
				});
			default:
				return t('saves.compat.none');
		}
	}

	function onkeydown(event: KeyboardEvent): void {
		if (event.ctrlKey && event.key.toLowerCase() === 'f') {
			event.preventDefault();
			searchInput?.focus();
			return;
		}
		if (event.defaultPrevented) return;
		if (
			event.key === 'Escape' &&
			savesStore.selectedId !== null &&
			!(event.target instanceof HTMLInputElement)
		) {
			event.preventDefault();
			savesStore.selectedId = null;
		}
	}

	function continueWith(save: Save): void {
		void launchStore.play({ save });
	}
</script>

<svelte:window {onkeydown} />

{#snippet bold(text: string)}
	<b class="font-semibold text-foreground">{text}</b>
{/snippet}

<div class="relative flex min-h-0 flex-1 flex-col">
	<div class="flex items-center gap-6 px-9 pt-7 pb-5">
		<h1
			class="font-blackletter text-title leading-none font-medium [text-box:trim-both_cap_alphabetic]"
		>
			{t('saves.title')}
		</h1>
		<p
			class="flex items-center gap-4 text-md font-medium whitespace-nowrap text-muted-foreground"
		>
			<span>
				<Message
					key="saves.stats.count"
					values={{ count: savesStore.list.length }}
				>
					{#snippet value(text)}
						{@render bold(text)}
					{/snippet}
				</Message>
			</span>
			<span>
				<Message
					key="saves.stats.withSnapshot"
					values={{ count: savesStore.withSnapshotCount }}
				>
					{#snippet value(text)}
						{@render bold(text)}
					{/snippet}
				</Message>
			</span>
		</p>
		<InputGroup.Root class="ml-4 min-w-40 flex-1">
			<InputGroup.Addon><SearchIcon /></InputGroup.Addon>
			<InputGroup.Input
				type="search"
				placeholder={t('saves.search')}
				aria-label={t('saves.search')}
				bind:ref={searchInput}
				bind:value={search}
			/>
			<InputGroup.Addon align="inline-end"
				><Kbd>{t('shortcuts.ctrl', { key: 'F' })}</Kbd
				></InputGroup.Addon
			>
		</InputGroup.Root>
	</div>

	<div class="flex items-center gap-2 px-9 pb-3">
		<DropdownMenu.Root>
			<DropdownMenu.Trigger class={chipClasses}>
				<ArrowDownUpIcon />
				{t(`saves.sort.${savesStore.sort}`)}
				<ChevronDownIcon />
			</DropdownMenu.Trigger>
			<DropdownMenu.Content align="start" class="min-w-44">
				<DropdownMenu.RadioGroup
					value={savesStore.sort}
					onValueChange={(value) =>
						(savesStore.sort = value as typeof savesStore.sort)}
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

	<div class="flex min-h-0 flex-1">
		<div class="min-h-0 flex-1 overflow-y-auto pb-6">
			{#if rows.length}
				<div
					class="mx-6 grid h-8 shrink-0 grid-cols-[28px_minmax(0,4fr)_80px_64px_minmax(0,1.3fr)] items-center gap-x-3 border-b text-sm font-semibold text-muted-foreground uppercase"
				>
					<span></span>
					<span class="truncate">{t('saves.columns.save')}</span>
					<span class="truncate text-right"
						>{t('saves.columns.saved')}</span
					>
					<span class="truncate text-right"
						>{t('saves.columns.size')}</span
					>
					<span class="truncate text-right"
						>{t('saves.columns.versus', {
							profile: profileName,
						})}</span
					>
				</div>
				<ul class="pt-1">
					{#each rows as save (save.id)}
						{@const isSelected = savesStore.selectedId === save.id}
						<li class="mx-6">
							<button
								type="button"
								class={[
									'grid h-[38px] w-full cursor-default grid-cols-[28px_minmax(0,4fr)_80px_64px_minmax(0,1.3fr)] items-center gap-x-3 rounded-md text-left text-sm text-muted-foreground select-none hover:bg-fill-1',
									isSelected &&
										'bg-pink-tint hover:bg-pink-tint-2',
								]}
								onclick={() =>
									(savesStore.selectedId = save.id)}
								ondblclick={() => continueWith(save)}
							>
								<span class="grid place-items-center">
									<SaveIcon
										class={[
											'size-4',
											isSelected
												? 'text-foreground-2'
												: 'text-foreground-4',
										]}
									/>
								</span>
								<span
									class="truncate font-medium text-foreground"
								>
									{save.file_name}
								</span>
								<span class="text-right font-mono">
									{formatDate(save.modified_at)}
								</span>
								<span class="text-right font-mono">
									{formatSize(save.size_bytes)}
								</span>
								<span class="flex min-w-0 justify-end truncate">
									<SaveVerdict
										verdict={savesStore.compatibilityOf(
											save
										)?.verdict ?? null}
										text={verdictText(save)}
									/>
								</span>
							</button>
						</li>
					{/each}
				</ul>
			{:else}
				<p class="py-24 text-center text-muted-foreground">
					{t('saves.empty')}
				</p>
			{/if}
		</div>
		{#if savesStore.selected}
			<SaveDetails save={savesStore.selected} />
		{/if}
	</div>
</div>
