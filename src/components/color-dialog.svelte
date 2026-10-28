<script lang="ts">
	import TagColorPicker from '@/components/tag-color-picker.svelte';
	import * as Dialog from '@/components/ui/dialog';

	import { t } from '@/lib/i18n';
	import type { TagColor } from '@/lib/models';

	type Props = {
		name: string | null;
		color: TagColor;
		onpick: (color: TagColor) => void;
		onclose: () => void;
	};

	let { name, color, onpick, onclose }: Props = $props();
</script>

<Dialog.Root
	open={name !== null}
	onOpenChange={(isOpen) => !isOpen && onclose()}
>
	<Dialog.Content class="sm:max-w-[360px]">
		<Dialog.Header>
			<Dialog.Title>
				{t('colorPicker.title', { name: name ?? '' })}
			</Dialog.Title>
		</Dialog.Header>
		<TagColorPicker {color} {onpick} />
	</Dialog.Content>
</Dialog.Root>
