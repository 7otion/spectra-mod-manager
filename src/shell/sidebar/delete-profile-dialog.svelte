<script lang="ts">
	import * as AlertDialog from '@/components/ui/alert-dialog';

	import { t } from '@/lib/i18n';
	import type { Profile } from '@/lib/models';
	import { LibraryStore, ProfilesStore } from '@/lib/store';

	let { profile = $bindable(null) }: { profile: Profile | null } = $props();

	const libraryStore = LibraryStore.get();
	const profilesStore = ProfilesStore.get();

	const contents = $derived(
		profile ? libraryStore.contentsOf(profile) : null
	);

	let isDeleting = false;

	async function remove(): Promise<void> {
		if (isDeleting) return;
		isDeleting = true;
		try {
			await profilesStore.delete(profile!);
			profile = null;
		} finally {
			isDeleting = false;
		}
	}
</script>

<AlertDialog.Root
	open={profile !== null}
	onOpenChange={(isOpen) => !isOpen && (profile = null)}
>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>
				{t('profiles.delete.title', { name: profile?.name ?? '' })}
			</AlertDialog.Title>
			<AlertDialog.Description>
				{t('profiles.delete.contents', {
					mods: t('profiles.delete.mods', {
						count: contents?.mods ?? 0,
					}),
					separators: t('profiles.delete.separators', {
						count: contents?.separators ?? 0,
					}),
				})}
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>{t('common.cancel')}</AlertDialog.Cancel>
			<AlertDialog.Action variant="destructive" onclick={remove}>
				{t('profiles.delete.confirm')}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
