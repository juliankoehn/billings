<script lang="ts">
  import type { CrmStatus } from "../../lib/api/generated/CrmStatus"

  const { status }: { status: CrmStatus | null } = $props()
</script>

{#if status}
  <span class="status-label" data-archived={status.archived || undefined}>
    <span class="crm-dot" data-crm-color={status.color} aria-hidden="true"></span>{status.label}
  </span>
{:else}
  <span class="muted">—</span>
{/if}

<style>
  .status-label {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    white-space: nowrap;
  }
  .status-label[data-archived] {
    color: var(--quiet);
  }
</style>
