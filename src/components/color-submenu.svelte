<script lang="ts">
	import PaletteIcon from '@lucide/svelte/icons/palette';
	import PlusIcon from '@lucide/svelte/icons/plus';

	import * as ContextMenu from '@/components/ui/context-menu';

	import { t } from '@/lib/i18n';
	import { TAG_PRESETS, Tag, type TagColor } from '@/lib/models';
	import { tagColor } from '@/lib/tag-swatches';

	type Props = {
		color: TagColor | null;
		hasNone?: boolean;
		onpick: (color: TagColor | null) => void;
		oncustom: () => void;
	};

	const NONE = 'none';

	let { color, hasNone = false, onpick, oncustom }: Props = $props();

	const selected = $derived.by(() => {
		if (color === null) return NONE;
		return Tag.isPreset(color) ? color : '';
	});

	function pick(option: string): void {
		const next = option === NONE ? null : (option as TagColor);
		if (next !== color) onpick(next);
	}
</script>

<ContextMenu.Sub>
	<ContextMenu.SubTrigger>
		<PaletteIcon />
		{t('colorPicker.change')}
	</ContextMenu.SubTrigger>
	<ContextMenu.SubContent>
		<ContextMenu.RadioGroup value={selected} onValueChange={pick}>
			{#if hasNone}
				<ContextMenu.RadioItem value={NONE}>
					<span
						class="size-2 shrink-0 rounded-full border border-muted-foreground"
					></span>
					{t('colorPicker.none')}
				</ContextMenu.RadioItem>
			{/if}
			{#each TAG_PRESETS as option (option)}
				<ContextMenu.RadioItem value={option}>
					<span
						class="size-2 shrink-0 rounded-full"
						style:background-color={tagColor(option)}
					></span>
					{t(`tags.colors.${option}`)}
				</ContextMenu.RadioItem>
			{/each}
		</ContextMenu.RadioGroup>
		<ContextMenu.Separator />
		<ContextMenu.Item onSelect={oncustom}>
			<PlusIcon />
			{t('colorPicker.custom')}
		</ContextMenu.Item>
	</ContextMenu.SubContent>
</ContextMenu.Sub>
