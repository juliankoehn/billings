<script lang="ts">
  import { CheckIcon } from "@lucide/svelte"
  import { Menu, MenuCheckboxItem, MenuContent, MenuItemIndicator, MenuTrigger } from "@ui-sdk/svelte/menu"
  import type { CustomList } from "../../lib/customList.svelte"

  const { custom }: { custom: CustomList } = $props()
  const toggle = (ids: string[], id: string, on: boolean) => (on ? [...ids.filter((x) => x !== id), id] : ids.filter((x) => x !== id))
  const tagChoices = $derived(custom.tags.filter((t) => !t.archived || custom.tagIds.includes(t.id)))
</script>

<Menu>
  <MenuTrigger aria-label="Status filtern">Status{custom.statusIds.length ? ` (${custom.statusIds.length})` : ""}</MenuTrigger>
  <MenuContent>
    {#each custom.statuses as s (s.id)}
      <MenuCheckboxItem
        value={s.id}
        checked={custom.statusIds.includes(s.id)}
        onCheckedChange={(on) => custom.setStatusFilter(toggle(custom.statusIds, s.id, on === true))}
      >
        <MenuItemIndicator keepMounted><CheckIcon size={14} aria-hidden="true" /></MenuItemIndicator>
        <span class="crm-dot" data-crm-color={s.color} aria-hidden="true"></span>
        {s.label}
      </MenuCheckboxItem>
    {/each}
  </MenuContent>
</Menu>

<Menu>
  <MenuTrigger aria-label="Tags filtern">Tags{custom.tagIds.length ? ` (${custom.tagIds.length})` : ""}</MenuTrigger>
  <MenuContent>
    {#each tagChoices as t (t.id)}
      <MenuCheckboxItem
        value={t.id}
        checked={custom.tagIds.includes(t.id)}
        onCheckedChange={(on) => custom.setTagFilter(toggle(custom.tagIds, t.id, on === true))}
      >
        <MenuItemIndicator keepMounted><CheckIcon size={14} aria-hidden="true" /></MenuItemIndicator>
        <span class="crm-dot" data-crm-color={t.color} aria-hidden="true"></span>
        {t.label}
      </MenuCheckboxItem>
    {:else}
      <p class="empty">Noch keine Tags.</p>
    {/each}
  </MenuContent>
</Menu>

<style>
  .empty {
    margin: 0;
    padding: 0.4rem 0.6rem;
    color: var(--quiet);
  }
</style>
