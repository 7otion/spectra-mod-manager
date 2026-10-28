<script lang="ts">
	import LogOutIcon from '@lucide/svelte/icons/log-out';
	import UserIcon from '@lucide/svelte/icons/user';

	import NexusConnectDialog from '@/components/nexus-connect-dialog.svelte';
	import NexusDisconnectDialog from '@/components/nexus-disconnect-dialog.svelte';
	import { Button } from '@/components/ui/button';

	import { t } from '@/lib/i18n';
	import {
		DOWNLOAD_FILTERS,
		NexusDownloadsStore,
		NexusStore,
	} from '@/lib/store';

	import SidebarCount from './sidebar-count.svelte';
	import SidebarDivider from './sidebar-divider.svelte';
	import SidebarHeading from './sidebar-heading.svelte';
	import SidebarItem from './sidebar-item.svelte';

	const nexusDownloadsStore = NexusDownloadsStore.get();
	const nexusStore = NexusStore.get();

	let isConnecting = $state(false);
	let isDisconnecting = $state(false);
</script>

<div class="flex flex-col pt-4 pb-1.5">
	<SidebarHeading title={t('sidebar.downloads.show')} />
	<ul class="flex flex-col gap-px">
		{#each DOWNLOAD_FILTERS as filter (filter)}
			<SidebarItem
				isActive={nexusDownloadsStore.filter === filter}
				onclick={() => (nexusDownloadsStore.filter = filter)}
			>
				<span
					class={[
						'size-[7px] shrink-0 rotate-45',
						nexusDownloadsStore.filter === filter
							? 'bg-pink'
							: 'border border-muted-foreground',
					]}
				></span>
				<span
					class={[
						'min-w-0 flex-1 truncate',
						filter === 'failed' && 'text-status-missing',
					]}
				>
					{t(`downloads.filters.${filter}`)}
				</span>
				<SidebarCount value={nexusDownloadsStore.countOf(filter)} />
			</SidebarItem>
		{/each}
	</ul>
</div>
<SidebarDivider />
<div class="flex flex-col pt-4">
	<SidebarHeading title={t('sidebar.downloads.nexus')}>
		{#snippet icon()}
			<img src="/nexus-logo.png" alt="" class="size-6" />
		{/snippet}
	</SidebarHeading>
	<div class="flex flex-col gap-3 px-4 pt-1">
		{#if nexusStore.isConnected}
			<div class="flex items-center gap-3">
				<span
					class="grid size-8 shrink-0 place-items-center rounded-full bg-fill-2"
				>
					<UserIcon class="size-4" />
				</span>
				<span class="flex min-w-0 flex-col leading-snug">
					<b class="truncate text-md font-semibold text-foreground">
						{nexusStore.userName}
					</b>
					<span class="text-xs text-muted-foreground">
						{t('sidebar.downloads.connected')}
					</span>
				</span>
			</div>
			<p class="text-xs text-muted-foreground">
				{t('sidebar.downloads.hint')}
			</p>
			<Button
				variant="ghost"
				size="sm"
				class="self-start"
				onclick={() => (isDisconnecting = true)}
			>
				<LogOutIcon />
				{t('settings.accounts.nexus.disconnect')}
			</Button>
		{:else}
			<p class="text-xs text-muted-foreground">
				{t('sidebar.downloads.hint')}
			</p>
			<Button
				variant="pink"
				size="sm"
				onclick={() => (isConnecting = true)}
			>
				{t('sidebar.downloads.connect')}
			</Button>
		{/if}
	</div>
</div>
<div class="flex-1"></div>
<p class="px-4 py-3 text-xs text-muted-foreground">
	{t('sidebar.downloads.steamHint')}
</p>

<NexusConnectDialog bind:open={isConnecting} />
<NexusDisconnectDialog bind:open={isDisconnecting} />
