<script lang="ts">
  import { Menu, MenuContent, MenuItem, MenuTrigger } from "@ui-sdk/svelte/menu"
  import type { CrmStatus } from "../../lib/api/generated/CrmStatus"

  interface Props {
    statuses: CrmStatus[]
    value: string | null
    onchange: (statusId: string) => Promise<void> | void
  }

  const { statuses, value, onchange }: Props = $props()
  const current = $derived(statuses.find((s) => s.id === value) ?? null)
  const choices = $derived(statuses.filter((s) => !s.archived))
</script>

<Menu onAction={(id) => (id !== value ? onchange(String(id)) : undefined)}>
  <MenuTrigger class="status-trigger" aria-label={`Status: ${current?.label ?? "ohne"}`}>
    <span class="crm-dot" data-crm-color={current?.color ?? "gray"} aria-hidden="true"></span>
    {current?.label ?? "Ohne Status"}
  </MenuTrigger>
  <MenuContent>
    {#each choices as s (s.id)}
      <MenuItem value={s.id}><span class="crm-dot" data-crm-color={s.color} aria-hidden="true"></span> {s.label}</MenuItem>
    {/each}
  </MenuContent>
</Menu>

<style>
  :global(.status-trigger) {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
  }
</style>
