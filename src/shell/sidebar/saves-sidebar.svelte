<script lang="ts">
	import { t } from '@/lib/i18n';
	import { SAVE_FILTERS, SavesStore } from '@/lib/store';

	import SidebarCount from './sidebar-count.svelte';
	import SidebarHeading from './sidebar-heading.svelte';
	import SidebarItem from './sidebar-item.svelte';

	const savesStore = SavesStore.get();
</script>

<div class="flex flex-col pt-4 pb-1.5">
	<SidebarHeading title={t('sidebar.saves.show')} />
	<ul class="flex flex-col gap-px">
		{#each SAVE_FILTERS as filter (filter)}
			<SidebarItem
				isActive={savesStore.filter === filter}
				onclick={() => (savesStore.filter = filter)}
			>
				<span
					class={[
						'size-[7px] shrink-0 rotate-45',
						savesStore.filter === filter
							? 'bg-pink'
							: 'border border-muted-foreground',
					]}
				></span>
				<span class="min-w-0 flex-1 truncate">
					{t(`saves.filters.${filter}`)}
				</span>
				<SidebarCount value={savesStore.countOf(filter)} />
			</SidebarItem>
		{/each}
	</ul>
</div>
<div class="flex-1"></div>
<p class="px-4 py-3 text-xs text-muted-foreground">
	{t('sidebar.saves.hint')}
</p>
