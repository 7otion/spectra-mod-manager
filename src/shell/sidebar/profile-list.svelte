<script lang="ts">
	import FileDownIcon from '@lucide/svelte/icons/file-down';
	import PlusIcon from '@lucide/svelte/icons/plus';

	import { t } from '@/lib/i18n';
	import type { Profile } from '@/lib/models';
	import { AppStore, ProfilesStore } from '@/lib/store';

	import DeleteProfileDialog from './delete-profile-dialog.svelte';
	import NewProfileDialog from './new-profile-dialog.svelte';
	import ProfileItem from './profile-item.svelte';
	import ShareProfileDialog from './share-profile-dialog.svelte';
	import SidebarHeadingAction from './sidebar-heading-action.svelte';
	import SidebarHeading from './sidebar-heading.svelte';

	const appStore = AppStore.get();
	const profilesStore = ProfilesStore.get();

	let isCreating = $state(false);
	let sharing = $state<Profile | null>(null);
	let deleting = $state<Profile | null>(null);
</script>

<div class="flex flex-col pt-4 pb-1.5">
	<SidebarHeading title={t('sidebar.profiles.title')}>
		<SidebarHeadingAction
			tooltip={t('sidebar.profiles.importTooltip')}
			onclick={() => appStore.openImportProfile()}
		>
			<FileDownIcon class="size-3.5" />
			{t('common.import')}
		</SidebarHeadingAction>
		<SidebarHeadingAction
			tooltip={t('sidebar.profiles.newTooltip')}
			onclick={() => (isCreating = true)}
		>
			<PlusIcon class="size-3.5" />
			{t('common.new')}
		</SidebarHeadingAction>
	</SidebarHeading>
	<ul class="flex flex-col gap-px">
		{#each profilesStore.list as profile (profile.id)}
			<ProfileItem
				{profile}
				onshare={() => (sharing = profile)}
				ondelete={() => (deleting = profile)}
			/>
		{/each}
	</ul>
</div>

<NewProfileDialog bind:open={isCreating} />
<ShareProfileDialog bind:profile={sharing} />
<DeleteProfileDialog bind:profile={deleting} />
