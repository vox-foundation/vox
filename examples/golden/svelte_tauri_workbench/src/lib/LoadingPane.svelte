<script lang="ts">
  interface Props {
    children?: import("svelte").Snippet;
  }
  let { children }: Props = $props();
</script>

<div class="vox-col">
  <span class="vox-badge">
    Loading
  </span>
  <p>
    Loading workbench...
  </p>
</div>

<style>
  .vox-col { display: flex; flex-direction: column; gap: var(--vox-gap-md, 0.75rem); }
</style>
