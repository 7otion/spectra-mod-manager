<script lang="ts" module>
	export type EnableBoxState = boolean | 'mixed';

	export { enableBox };
</script>

{#snippet enableBox(
	state: EnableBoxState,
	label: string,
	onclick: (event: MouseEvent) => void,
	color: string | null = null
)}
	<button
		type="button"
		role="checkbox"
		aria-checked={state === 'mixed' ? 'mixed' : state}
		aria-label={label}
		class="group/enable grid size-4 cursor-pointer place-items-center outline-0"
		style:--enable={color ?? 'var(--pink)'}
		{onclick}
		ondblclick={(event) => event.stopPropagation()}
	>
		<span
			class={[
				'size-2.5 rotate-45 rounded-[2px] transition-[background-color,box-shadow] duration-120',
				state === true &&
					'bg-(--enable) shadow-[0_0_4px_var(--enable),0_0_10px_color-mix(in_srgb,var(--enable)_55%,transparent)]',
				state === 'mixed' &&
					'bg-(--enable)/25 shadow-[inset_0_0_0_1.5px_var(--enable)]',
				state === false &&
					'shadow-[inset_0_0_0_1.5px_var(--text-4)] group-hover/enable:shadow-[inset_0_0_0_1.5px_var(--text-3)]',
			]}
		></span>
	</button>
{/snippet}
