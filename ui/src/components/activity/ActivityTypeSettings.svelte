<script lang="ts">
  import { ArrowDownIcon, ArrowUpIcon } from "@lucide/svelte"
  import { Button } from "@ui-sdk/svelte/button"
  import { Input } from "@ui-sdk/svelte/input"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { useActivities } from "../../lib/activities.svelte"
  import { toApiError, useApi } from "../../lib/api/client"
  import type { ActivityType } from "../../lib/api/generated/ActivityType"
  import type { CrmColor } from "../../lib/api/generated/CrmColor"
  import CrmColorSelect from "../crm/CrmColorSelect.svelte"
  import { iconFor, ICON_ITEMS } from "./icons"

  const api = useApi()
  const center = useActivities()
  let types = $state<ActivityType[]>([])
  let busy = $state(false)
  let error = $state<string | null>(null)
  let newName = $state("")

  async function load() {
    types = await api.activityTypesList()
  }

  $effect(() => {
    load().catch((e) => (error = toApiError(e).message))
  })

  async function run(action: () => Promise<unknown>) {
    busy = true
    try {
      await action()
      error = null
    } catch (e) {
      const err = toApiError(e)
      error = err.issues[0]?.message ?? err.message
    } finally {
      busy = false
      await load().catch(() => {})
      void center.loadTypes().catch(() => {})
    }
  }

  const update = (t: ActivityType, patch: Partial<Pick<ActivityType, "name" | "icon" | "color">>) =>
    run(() => api.activityTypeUpdate(t.id, { name: t.name, icon: t.icon, color: t.color, ...patch }))

  function rename(t: ActivityType, input: HTMLInputElement) {
    if (input.value.trim() === t.name) return
    void update(t, { name: input.value })
  }

  function move(index: number, delta: number) {
    const ids = types.map((t) => t.id)
    const j = index + delta
    if (j < 0 || j >= ids.length) return
    ;[ids[index], ids[j]] = [ids[j], ids[index]]
    void run(() => api.activityTypesReorder(ids))
  }

  function add(event: SubmitEvent) {
    event.preventDefault()
    void run(async () => {
      await api.activityTypeCreate({ name: newName, icon: "check-square", color: "gray" })
      newName = ""
    })
  }
</script>

<section class="crm-status" aria-labelledby="activity-types-heading">
  <h2 class="section-title" id="activity-types-heading">Aktivitätstypen</h2>
  <p class="muted intro">Typen gelten für alle Aktivitäten. Archivierte Typen bleiben an bestehenden Aktivitäten, lassen sich aber nicht neu wählen. Löschen geht nur, solange ein Typ unbenutzt ist.</p>
  <ul class="crm-rows" aria-label="Aktivitätstypen">
    {#each types as t, index (t.id)}
      {@const Icon = iconFor(t.icon)}
      <li data-archived={t.archived ? "" : undefined}>
        <span class="type-icon" data-crm-color={t.color} aria-hidden="true"><Icon size={16} /></span>
        <Input
          class="crm-label"
          aria-label={`Name von ${t.name}`}
          value={t.name}
          disabled={busy}
          onchange={(e) => rename(t, e.currentTarget)}
          onkeydown={(e) => { if (e.key === "Enter") { e.preventDefault(); rename(t, e.currentTarget) } }}
        />
        <Select value={t.icon} items={ICON_ITEMS} disabled={busy} onValueChange={(v) => { if (typeof v === "string" && v !== t.icon) void update(t, { icon: v }) }}>
          <SelectTrigger aria-label={`Symbol von ${t.name}`} class="icon-trigger"><SelectValue /></SelectTrigger>
          <SelectContent>
            {#each ICON_ITEMS as i (i.value)}
              {@const ItemIcon = iconFor(i.value)}
              <SelectItem value={i.value}><ItemIcon size={14} aria-hidden="true" /> {i.label}</SelectItem>
            {/each}
          </SelectContent>
        </Select>
        <CrmColorSelect value={t.color} label={`Farbe von ${t.name}`} disabled={busy} onchange={(c: CrmColor) => update(t, { color: c })} />
        {#if t.archived}<span class="muted crm-badge">archiviert</span>{/if}
        <span class="row-actions">
          <Button type="button" class="quiet-button icon-button" aria-label={`${t.name} nach oben`} disabled={busy || index === 0} onclick={() => move(index, -1)}><ArrowUpIcon aria-hidden="true" /></Button>
          <Button type="button" class="quiet-button icon-button" aria-label={`${t.name} nach unten`} disabled={busy || index === types.length - 1} onclick={() => move(index, 1)}><ArrowDownIcon aria-hidden="true" /></Button>
          {#if t.archived}
            <Button type="button" class="quiet-button" aria-label={`${t.name} wiederherstellen`} disabled={busy} onclick={() => run(() => api.activityTypeRestore(t.id))}>Wiederherstellen</Button>
          {:else}
            <Button type="button" class="quiet-button" aria-label={`${t.name} archivieren`} disabled={busy} onclick={() => run(() => api.activityTypeArchive(t.id))}>Archivieren</Button>
          {/if}
          {#if !t.systemKey}
            <Button type="button" class="quiet-button" aria-label={`${t.name} löschen`} disabled={busy} onclick={() => run(() => api.activityTypeDelete(t.id))}>Löschen</Button>
          {/if}
        </span>
      </li>
    {/each}
  </ul>
  {#if error}<p class="bad" role="alert">{error}</p>{/if}
  <form class="crm-add" onsubmit={add}>
    <Input aria-label="Neuer Typ" placeholder="Neuer Typ" bind:value={newName} autocomplete="off" />
    <Button type="submit" disabled={busy}>Typ hinzufügen</Button>
  </form>
</section>

<style>
  .type-icon {
    display: inline-grid;
    place-items: center;
    width: 1.5rem;
    color: var(--crm-color);
  }
  .intro {
    max-width: 70ch;
  }
  :global(.icon-trigger) {
    min-width: 9rem;
  }
</style>
