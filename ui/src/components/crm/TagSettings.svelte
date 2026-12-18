<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { Input } from "@ui-sdk/svelte/input"
  import { toApiError, useApi } from "../../lib/api/client"
  import type { CrmColor } from "../../lib/api/generated/CrmColor"
  import type { Tag } from "../../lib/api/generated/Tag"
  import CrmColorSelect from "./CrmColorSelect.svelte"

  const api = useApi()
  let tags = $state<Tag[]>([])
  let busy = $state(false)
  let error = $state<string | null>(null)
  let newLabel = $state("")

  async function load() {
    tags = await api.tagsList()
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
      error = toApiError(e).message
    } finally {
      busy = false
      await load().catch(() => {})
    }
  }

  function rename(t: Tag, input: HTMLInputElement) {
    if (input.value.trim() === t.label) return
    void run(() => api.tagUpdate(t.id, input.value, t.color))
  }

  const recolor = (t: Tag, color: CrmColor) => run(() => api.tagUpdate(t.id, t.label, color))

  function add(event: SubmitEvent) {
    event.preventDefault()
    void run(async () => {
      await api.tagCreate(newLabel, "gray")
      newLabel = ""
    })
  }
</script>

<section class="crm-tags" aria-labelledby="tags-heading">
  <h2 class="section-title" id="tags-heading">Tags</h2>
  <p class="muted intro">Tags gelten gemeinsam für Firmen und Kontakte. Archivierte Tags bleiben an Datensätzen, lassen sich aber nicht neu vergeben.</p>
  {#if tags.length}
    <ul class="crm-rows" aria-label="Tags">
      {#each tags as t (t.id)}
        <li data-archived={t.archived ? "" : undefined}>
          <span class="crm-dot" data-crm-color={t.color} aria-hidden="true"></span>
          <Input
            class="crm-label"
            aria-label={`Bezeichnung von ${t.label}`}
            value={t.label}
            disabled={busy}
            onchange={(e) => rename(t, e.currentTarget)}
            onkeydown={(e) => { if (e.key === "Enter") { e.preventDefault(); rename(t, e.currentTarget) } }}
          />
          <CrmColorSelect value={t.color} label={`Farbe von ${t.label}`} disabled={busy} onchange={(c) => recolor(t, c)} />
          {#if t.archived}<span class="muted crm-badge">archiviert</span>{/if}
          <span class="row-actions">
            {#if t.archived}
              <Button type="button" class="quiet-button" aria-label={`${t.label} wiederherstellen`} disabled={busy} onclick={() => run(() => api.tagUnarchive(t.id))}>Wiederherstellen</Button>
            {:else}
              <Button type="button" class="quiet-button" aria-label={`${t.label} archivieren`} disabled={busy} onclick={() => run(() => api.tagArchive(t.id))}>Archivieren</Button>
            {/if}
          </span>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="muted empty">Noch keine Tags.</p>
  {/if}
  {#if error}<p class="bad" role="alert">{error}</p>{/if}
  <form class="crm-add" onsubmit={add}>
    <Input aria-label="Neuer Tag" placeholder="Neuer Tag" bind:value={newLabel} autocomplete="off" />
    <Button type="submit" disabled={busy}>Tag hinzufügen</Button>
  </form>
</section>
