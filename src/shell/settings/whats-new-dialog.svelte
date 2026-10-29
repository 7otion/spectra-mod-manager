<script lang="ts">
	import * as Dialog from '@/components/ui/dialog';

	import { t } from '@/lib/i18n';

	type Props = {
		open: boolean;
		version: string;
		changelog: readonly string[];
	};

	let { open = $bindable(false), version, changelog }: Props = $props();
</script>

<Dialog.Root bind:open>
	<Dialog.Content class="sm:max-w-[480px]">
		<Dialog.Header>
			<Dialog.Title>
				{t('settings.whatsNew.title', { version })}
			</Dialog.Title>
		</Dialog.Header>

		<div class="-mx-5 max-h-[min(420px,50vh)] overflow-y-auto">
			<ul
				class="flex list-disc flex-col gap-2 pr-5 pl-10 marker:text-muted-foreground"
			>
				{#each changelog as item, index (index)}
					<li>{item}</li>
				{/each}
			</ul>
		</div>
	</Dialog.Content>
</Dialog.Root>
