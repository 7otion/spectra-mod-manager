<script lang="ts" module>
	export { diamond };
</script>

{#snippet diamond(isActive: boolean, isGlowing = false)}
	<span
		class={[
			'size-[7px] shrink-0 rotate-45',
			isActive &&
				isGlowing &&
				'bg-pink-deep shadow-[0_0_6px_rgba(255,77,148,0.6)]',
			isActive && !isGlowing && 'bg-pink',
			!isActive && 'border border-muted-foreground',
		]}
	></span>
{/snippet}
