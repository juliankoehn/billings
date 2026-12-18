<script lang="ts">
  import { ArrowDownIcon, ArrowUpIcon } from "@lucide/svelte"
  import { Button } from "@ui-sdk/svelte/button"
  import { Field, FieldLabel } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { toApiError, useApi } from "../../lib/api/client"
  import type { CrmColor } from "../../lib/api/generated/CrmColor"
  import type { CrmModel } from "../../lib/api/generated/CrmModel"
  import type { CrmStatus } from "../../lib/api/generated/CrmStatus"
  import CrmColorSelect from "./CrmColorSelect.svelte"

  interface Props {
    model: CrmModel
  }

  const { model }: Props = $props()
  const api = useApi()
  const NONE = "none"

  let statuses = $state<CrmStatus[]>([])
  let after = $state<string | null>(null)
  let busy = $state(false)
  let error = $state<string | null>(null)
  let newLabel = $state("")

  const afterItems = $derived([
    { value: NONE, label: "nicht ändern" },
    ...statuses.filter((s) => !s.archived || s.id === after).map((s) => ({ value: s.id, label: s.label })),
  ])

  async function load() {
    const m = model
    const [list, target] = await Promise.all([api.crmStatuses(m), api.crmStatusAfterFirstInvoice(m)])
    if (m !== model) return
    statuses = list
    after = target
  }

  $effect(() => {
    void model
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

  function rename(s: CrmStatus, input: HTMLInputElement) {
    if (input.value.trim() === s.label) return
    void run(() => api.crmStatusUpdate(s.id, input.value, s.color))
  }

  const recolor = (s: CrmStatus, color: CrmColor) => run(() => api.crmStatusUpdate(s.id, s.label, color))

  function move(index: number, delta: number) {
    const ids = statuses.map((s) => s.id)
    const j = index + delta
    if (j < 0 || j >= ids.length) return
    ;[ids[index], ids[j]] = [ids[j], ids[index]]
    void run(() => api.crmStatusesReorder(model, ids))
  }

  function add(event: SubmitEvent) {
    event.preventDefault()
    void run(async () => {
      await api.crmStatusCreate(model, newLabel, "gray")
      newLabel = ""
    })
  }

  function setAfter(value: unknown) {
    const id = value === NONE || value == null ? null : (value as string)
    if (id === after) return
    void run(() => api.crmStatusSetAfterFirstInvoice(model, id))
  }
</script>

<section class="crm-status" aria-labelledby="status-heading">
  <h2 class="section-title" id="status-heading" tabindex="-1">Status</h2>
  <ul class="crm-rows" aria-label="Status">
    {#each statuses as s, index (s.id)}
      <li data-archived={s.archived ? "" : undefined}>
        <span class="crm-dot" data-crm-color={s.color} aria-hidden="true"></span>
        <Input
          class="crm-label"
          aria-label={`Bezeichnung von ${s.label}`}
          value={s.label}
          disabled={busy}
          onchange={(e) => rename(s, e.currentTarget)}
          onkeydown={(e) => { if (e.key === "Enter") { e.preventDefault(); rename(s, e.currentTarget) } }}
        />
        <CrmColorSelect value={s.color} label={`Farbe von ${s.label}`} disabled={busy} onchange={(c) => recolor(s, c)} />
        {#if s.archived}<span class="muted crm-badge">archiviert</span>{/if}
        <span class="row-actions">
          <Button type="button" class="quiet-button icon-button" aria-label={`${s.label} nach oben`} disabled={busy || index === 0} onclick={() => move(index, -1)}><ArrowUpIcon aria-hidden="true" /></Button>
          <Button type="button" class="quiet-button icon-button" aria-label={`${s.label} nach unten`} disabled={busy || index === statuses.length - 1} onclick={() => move(index, 1)}><ArrowDownIcon aria-hidden="true" /></Button>
          {#if s.archived}
            <Button type="button" class="quiet-button" aria-label={`${s.label} wiederherstellen`} disabled={busy} onclick={() => run(() => api.crmStatusUnarchive(s.id))}>Wiederherstellen</Button>
          {:else}
            <Button type="button" class="quiet-button" aria-label={`${s.label} archivieren`} disabled={busy} onclick={() => run(() => api.crmStatusArchive(s.id))}>Archivieren</Button>
          {/if}
          <Button type="button" class="quiet-button" aria-label={`${s.label} löschen`} disabled={busy} onclick={() => run(() => api.crmStatusDelete(s.id))}>Löschen</Button>
        </span>
      </li>
    {/each}
  </ul>
  {#if error}<p class="bad" role="alert">{error}</p>{/if}
  <form class="crm-add" onsubmit={add}>
    <Input aria-label="Neuer Status" placeholder="Neuer Status" bind:value={newLabel} autocomplete="off" />
    <Button type="submit" disabled={busy}>Status hinzufügen</Button>
  </form>
  <Field class="crm-after">
    <FieldLabel>Nach erster Rechnung</FieldLabel>
    <Select value={after ?? NONE} onValueChange={setAfter} items={afterItems} disabled={busy}>
      <SelectTrigger><SelectValue /></SelectTrigger>
      <SelectContent>
        {#each afterItems as i (i.value)}<SelectItem value={i.value}>{i.label}</SelectItem>{/each}
      </SelectContent>
    </Select>
    <p class="muted hint">Status, den Empfänger beim Stellen ihrer ersten Rechnung bekommen. Weiter fortgeschrittene Status bleiben.</p>
  </Field>
</section>
