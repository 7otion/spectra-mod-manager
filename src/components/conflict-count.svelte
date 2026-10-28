<script lang="ts">
	import { SIDE_PILL, type Side } from '@/lib/conflict-sides';
	import { cn } from '@/lib/utils';

	type Props = {
		side: Side;
		count: number;
	};

	let { side, count }: Props = $props();
</script>

<span
	class={cn(
		'rounded-md px-1.5 py-0.5 font-mono text-xs tabular-nums',
		SIDE_PILL[side]
	)}
>
	{count}
</span>
