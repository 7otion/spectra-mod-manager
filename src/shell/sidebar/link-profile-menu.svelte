<script lang="ts">
	import Link2Icon from '@lucide/svelte/icons/link-2';

	import * as DropdownMenu from '@/components/ui/dropdown-menu';

	import { t } from '@/lib/i18n';
	import type { Group } from '@/lib/models';
	import { GroupsStore, LoadOrderStore, ProfilesStore } from '@/lib/store';

	import { HEADING_ACTION } from './sidebar-heading-action.svelte';

	let { group }: { group: Group } = $props();

	const groupsStore = GroupsStore.get();
	const loadOrderStore = LoadOrderStore.get();
	const profilesStore = ProfilesStore.get();

	const unlinked = $derived(groupsStore.unlinkedProfiles(group));
</script>

<DropdownMenu.Root>
	<DropdownMenu.Trigger class={HEADING_ACTION}>
		<Link2Icon class="size-3.5" />
		{t('sidebar.linkedIn.link')}
	</DropdownMenu.Trigger>
	<DropdownMenu.Content align="end" class="min-w-52">
		{#each unlinked as profile (profile.id)}
			<DropdownMenu.Item
				onSelect={() => loadOrderStore.linkGroup(group, profile)}
			>
				<span
					class={[
						'size-[7px] shrink-0 rotate-45',
						profile === profilesStore.active
							? 'bg-pink'
							: 'border border-muted-foreground',
					]}
				></span>
				{profile.name}
			</DropdownMenu.Item>
		{:else}
			<DropdownMenu.Item disabled>
				{profilesStore.list.length
					? t('sidebar.linkedIn.allLinked')
					: t('sidebar.linkedIn.noProfiles')}
			</DropdownMenu.Item>
		{/each}
	</DropdownMenu.Content>
</DropdownMenu.Root>
