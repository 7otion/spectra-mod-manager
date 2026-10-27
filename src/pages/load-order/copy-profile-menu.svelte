<script lang="ts">
	import CopyIcon from '@lucide/svelte/icons/copy';
	import { toast } from 'svelte-sonner';

	import { Button } from '@/components/ui/button';
	import * as DropdownMenu from '@/components/ui/dropdown-menu';

	import { t } from '@/lib/i18n';
	import type { Profile } from '@/lib/models';
	import { LibraryStore, ProfilesStore } from '@/lib/store';
	import { toastError } from '@/lib/utils';

	const libraryStore = LibraryStore.get();
	const profilesStore = ProfilesStore.get();

	const others = $derived(
		profilesStore.list.filter((profile) => profile !== profilesStore.active)
	);

	async function copyFrom(profile: Profile): Promise<void> {
		const target = profilesStore.active;
		if (!target) return;
		try {
			const count = await profilesStore.copyInto(profile, target);
			toast.success(
				t('loadOrder.empty.copied', { count, name: profile.name })
			);
		} catch (error) {
			toastError(error);
		}
	}
</script>

<DropdownMenu.Root>
	<DropdownMenu.Trigger>
		{#snippet child({ props })}
			<Button {...props} variant="secondary">
				<CopyIcon class="size-3.5" />
				{t('loadOrder.empty.copyFrom')}
			</Button>
		{/snippet}
	</DropdownMenu.Trigger>
	<DropdownMenu.Content align="start" class="min-w-52">
		{#each others as profile (profile.id)}
			<DropdownMenu.Item onSelect={() => copyFrom(profile)}>
				<span class="min-w-0 flex-1 truncate">{profile.name}</span>
				<span class="ml-auto font-mono text-xs text-muted-foreground">
					{libraryStore.entriesOf(profile).length}
				</span>
			</DropdownMenu.Item>
		{:else}
			<DropdownMenu.Item disabled>
				{t('loadOrder.empty.copyNone')}
			</DropdownMenu.Item>
		{/each}
	</DropdownMenu.Content>
</DropdownMenu.Root>
