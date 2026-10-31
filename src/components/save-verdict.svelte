<script lang="ts" module>
	import type { LucideIcon } from '@lucide/svelte';
	import ArrowDownUpIcon from '@lucide/svelte/icons/arrow-down-up';
	import CircleCheckIcon from '@lucide/svelte/icons/circle-check';
	import CircleXIcon from '@lucide/svelte/icons/circle-x';
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';

	import type { Compatibility } from '@/lib/store';

	type VerdictMark = { icon: LucideIcon; color: string; pill: string };

	export const VERDICT_MARKS: Record<Compatibility['verdict'], VerdictMark> =
		{
			ok: {
				icon: CircleCheckIcon,
				color: 'text-status-ok',
				pill: 'bg-status-ok/12',
			},
			order: {
				icon: ArrowDownUpIcon,
				color: 'text-status-warn',
				pill: 'bg-status-warn/12',
			},
			bad: {
				icon: TriangleAlertIcon,
				color: 'text-status-missing',
				pill: 'bg-status-missing/12',
			},
		};
	export const NO_VERDICT_COLOR = 'text-quiet-1';
</script>

<script lang="ts">
	import { cn } from '@/lib/utils';

	type Props = {
		verdict: Compatibility['verdict'] | null;
		text: string;
		size?: 'sm' | 'md' | 'lg';
	};

	let { verdict, text, size = 'md' }: Props = $props();

	const mark = $derived(
		verdict
			? VERDICT_MARKS[verdict]
			: { icon: CircleXIcon, color: NO_VERDICT_COLOR, pill: 'bg-fill-1' }
	);
</script>

<span
	class={cn(
		'inline-flex shrink-0 items-center gap-1.5 rounded-full font-bold whitespace-nowrap',
		size === 'sm' && 'h-5 px-2 text-2xs',
		size === 'md' && 'h-[22px] px-2 text-xs',
		size === 'lg' && 'h-[26px] px-2.5 text-sm',
		mark.color,
		mark.pill
	)}
>
	<mark.icon class="size-3.5" />
	{text}
</span>
