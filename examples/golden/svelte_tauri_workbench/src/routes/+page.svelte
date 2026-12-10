<script lang="ts">
  import WorkbenchView from "$lib/WorkbenchView.svelte";
  let { data }: { data: { data: any } } = $props();
</script>

<WorkbenchView data={data.data} />
