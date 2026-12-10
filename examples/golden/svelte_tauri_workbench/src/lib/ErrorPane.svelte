<script lang="ts">
  interface Props {
    children?: import("svelte").Snippet;
  }
  let { children }: Props = $props();
</script>

<section class="vox-card">
  <h2>
    Workbench Error
  </h2>
  <p>
    Unable to load tasks
  </p>
</section>

<style>
  .vox-card { border-radius: var(--vox-radius-md, 0.75rem); padding: var(--vox-space-4, 1rem); }
</style>
