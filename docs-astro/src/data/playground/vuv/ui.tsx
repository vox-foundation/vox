<script lang="ts">
  import { create_task } from "./vox-client";
  interface Props {
    data: Array<string>;
    children?: import("svelte").Snippet;
  }
  let { data, children }: Props = $props();
  let draft_title = $state<string>("");
  let status_label = $state<string>("Ready");
  let event_count = $state<number>(0);
  let has_draft = $derived(draft_title !== "");
</script>

<div class="vox-col">
  <header class="vox-surface-header">
    <h2>
      Svelte 5 + Tauri 2 Workbench
    </h2>
    <div class="vox-row">
      <span class="vox-badge">
        {status_label}
      </span>
      <p>
        Typed IPC + Channel&lt;T&gt;
      </p>
    </div>
  </header>
  <div class="vox-panel">
    <div class="vox-row">
      <input placeholder="New workbench task" bind:value={draft_title} />
      <button type="button" onclick={async () => {
    void Promise.resolve(create_task({ title: draft_title })).catch((__e) => { console.error("[vox] endpoint 'create_task' failed (fire-and-forget):", __e); });
    status_label = "Created";
    event_count = event_count + 1;
    draft_title = "";
  }}>
        Create Task
      </button>
    </div>
  </div>
  <section class="vox-card">
    <h2>
      Active Tasks
    </h2>
    {#each data as task (task)}
      <div class="vox-row">
        <p>
          {task}
        </p>
        <span class="vox-badge">
          Queued
        </span>
      </div>
    {/each}
  </section>
</div>

<style>
  .vox-col { display: flex; flex-direction: column; gap: var(--vox-gap-md, 0.75rem); }
  .vox-row { display: flex; flex-direction: row; flex-wrap: wrap; gap: var(--vox-gap-md, 0.75rem); align-items: center; }
  .vox-card { border-radius: var(--vox-radius-md, 0.75rem); padding: var(--vox-space-4, 1rem); }
</style>
