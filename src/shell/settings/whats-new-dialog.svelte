<script lang="ts">
	import type { Update } from '@tauri-apps/plugin-updater';

	import * as Dialog from '@/components/ui/dialog';

	import { t } from '@/lib/i18n';

	type Props = {
		open: boolean;
		update: Update;
	};

	let { open = $bindable(false), update }: Props = $props();
</script>

<Dialog.Root bind:open>
	<Dialog.Content class="sm:max-w-[480px]">
		<Dialog.Header>
			<Dialog.Title>
				{t('settings.whatsNew.title', { version: update.version })}
			</Dialog.Title>
		</Dialog.Header>

		<div class="-mx-5 h-[min(420px,50vh)] overflow-y-auto">
			<p class="px-5 whitespace-pre-wrap">{update.body}</p>
		</div>
	</Dialog.Content>
</Dialog.Root>
