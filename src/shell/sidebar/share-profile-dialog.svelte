<script lang="ts">
	import { toast } from 'svelte-sonner';
	import ClipboardCopyIcon from '@lucide/svelte/icons/clipboard-copy';
	import SaveIcon from '@lucide/svelte/icons/save';

	import { Button } from '@/components/ui/button';
	import { Checkbox } from '@/components/ui/checkbox';
	import * as Dialog from '@/components/ui/dialog';
	import * as Field from '@/components/ui/field';

	import { t } from '@/lib/i18n';
	import type { Profile } from '@/lib/models';
	import { LibraryStore } from '@/lib/store';

	import { ProfileShare } from './profile-share.svelte';

	let { profile = $bindable(null) }: { profile: Profile | null } = $props();

	const libraryStore = LibraryStore.get();
	const share = new ProfileShare();

	const contents = $derived(
		profile ? libraryStore.contentsOf(profile) : null
	);

	let isBusy = $state(false);

	async function saveFile(): Promise<void> {
		isBusy = true;
		try {
			const isSaved = await share.saveFile(
				profile!,
				t('profiles.share.fileFilter')
			);
			if (!isSaved) return;
			toast.success(t('profiles.share.saved', { name: profile!.name }));
			profile = null;
		} finally {
			isBusy = false;
		}
	}

	async function copy(): Promise<void> {
		isBusy = true;
		try {
			await share.copy(profile!);
			toast.success(t('profiles.share.copied', { name: profile!.name }));
			profile = null;
		} finally {
			isBusy = false;
		}
	}
</script>

<Dialog.Root
	open={profile !== null}
	onOpenChange={(isOpen) => !isOpen && (profile = null)}
>
	<Dialog.Content class="gap-5 sm:max-w-[480px]">
		<Dialog.Header>
			<Dialog.Title>
				{t('profiles.share.title', { name: profile?.name ?? '' })}
			</Dialog.Title>
			<Dialog.Description>
				{t('profiles.share.description', {
					mods: contents?.mods ?? 0,
					enabled: contents?.enabledMods ?? 0,
				})}
			</Dialog.Description>
		</Dialog.Header>

		<Field.Field orientation="horizontal">
			<Checkbox
				id="share-only-enabled"
				bind:checked={share.isOnlyEnabled}
			/>
			<Field.Content>
				<Field.Label for="share-only-enabled">
					{t('profiles.share.onlyEnabled')}
				</Field.Label>
				<Field.Description>
					{t('profiles.share.onlyEnabledHint')}
				</Field.Description>
			</Field.Content>
		</Field.Field>

		<Dialog.Footer>
			<Button variant="secondary" disabled={isBusy} onclick={copy}>
				<ClipboardCopyIcon />
				{t('profiles.share.copy')}
			</Button>
			<Button disabled={isBusy} onclick={saveFile}>
				<SaveIcon />
				{t('profiles.share.save')}
			</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
