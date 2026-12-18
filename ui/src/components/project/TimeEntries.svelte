<script lang="ts">
  import { Check, Pencil, Play, Trash2 } from "@lucide/svelte"
  import { Button } from "@ui-sdk/svelte/button"
  import { Checkbox, CheckboxIndicator } from "@ui-sdk/svelte/checkbox"
  import { DateInput } from "@ui-sdk/svelte/date-input"
  import { Field, FieldLabel } from "@ui-sdk/svelte/field"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { toApiError, useApi } from "../../lib/api/client"
  import type { Project } from "../../lib/api/generated/Project"
  import type { TimeEntry } from "../../lib/api/generated/TimeEntry"
  import { formatDuration, parseDuration } from "../../lib/duration"
  import { formatQuantity, parseQuantity } from "../../lib/quantity"
  import type { Settings } from "../../lib/api/generated/Settings"
  import { createErrors } from "../../lib/errors.svelte"
  import { formatDate, todayIso } from "../../lib/format"
  import { formatClock, useTimer } from "../../lib/timer.svelte"
  import { toast } from "../../lib/toast"
  import TextField from "../TextField.svelte"
  import BillHoursDialog from "./BillHoursDialog.svelte"

  interface Props {
    project: Project
    onchanged: () => void
  }

  const { project, onchanged }: Props = $props()
  const api = useApi()
  const timer = useTimer()
  const errors = createErrors()
  const id = $props.id()

  let settings = $state<Settings | null>(null)
  let entries = $state<TimeEntry[]>([])
  let date = $state<string | null>(todayIso())
  let duration = $state("")
  let durationError = $state<string | undefined>()
  let note = $state("")
  let service = $state<string | null>(null)
  let billable = $state(true)
  let editing = $state<string | null>(null)
  let billOpen = $state(false)
  let saving = $state(false)

  $effect(() => {
    void api.settingsGet().then((v) => (settings = v))
  })

  async function reload() {
    entries = await api.timeList(project.id)
  }

  $effect(() => {
    void timer.changes
    void reload()
  })

  $effect(() => {
    service ??= project.rates[0]?.articleId ?? null
  })

  const unitLabel = (code: string) => settings?.units.find((u) => u.code === code)?.label ?? code
  const rate = $derived(project.rates.find((r) => r.articleId === service))
  // Leistungen in Stunden erfassen Zeit; alle anderen (Tag, Pauschale, Stück …) eine Menge.
  const byQuantity = $derived(!!rate && rate.unitCode !== "HUR")
  const unitName = $derived(rate ? unitLabel(rate.unitCode) : "")
  const runningHere = $derived(timer.running?.entry.projectId === project.id)
  const open = $derived(entries.filter((e) => e.billable && !e.invoiceId && !e.runningSince))

  function reset() {
    editing = null
    duration = ""
    note = ""
    billable = true
    durationError = undefined
    errors.clear()
  }

  function edit(e: TimeEntry) {
    editing = e.id
    date = e.date
    duration = (e.quantity ?? null) !== null ? formatQuantity(e.quantity!) : formatDuration(e.minutes).replace(" h", "")
    note = e.note
    service = e.articleId
    billable = e.billable
  }

  async function save(event: SubmitEvent) {
    event.preventDefault()
    const minutes = byQuantity ? 0 : parseDuration(duration)
    const quantity = byQuantity ? parseQuantity(duration) : null
    const invalid = byQuantity ? quantity === null : minutes === null
    durationError = invalid ? (byQuantity ? "Menge z. B. 1, 0,5 oder 2,5" : "Dauer z. B. 1:30, 1,5 oder 90m") : undefined
    if (invalid || minutes === null || !date) return
    saving = true
    try {
      const input = { projectId: project.id, date, minutes, quantity, note, articleId: service, billable: project.billable && billable }
      if (editing) await api.timeUpdate(editing, input)
      else await api.timeCreate(input)
      toast(editing ? "Buchung gespeichert" : byQuantity ? `${duration} ${unitName} erfasst` : `${formatDuration(minutes)} erfasst`)
      reset()
      await reload()
      onchanged()
    } catch (e) {
      errors.take(e)
    } finally {
      saving = false
    }
  }

  async function remove(e: TimeEntry) {
    try {
      await api.timeDelete(e.id)
      await reload()
      onchanged()
    } catch (err) {
      toast(toApiError(err).message)
    }
  }

  async function toggleTimer() {
    try {
      if (runningHere) await timer.stop()
      else await timer.start(project.id)
      onchanged()
    } catch (e) {
      toast(toApiError(e).message)
    }
  }

  const entryUnit = (e: TimeEntry) => unitLabel(project.rates.find((r) => r.articleId === e.articleId)?.unitCode ?? "")

  function status(e: TimeEntry): string {
    if (e.runningSince) return "läuft"
    if (!e.billable) return "nicht abrechenbar"
    if (e.invoiceId) return e.invoiceNumber ?? "im Entwurf"
    return "offen"
  }
</script>

<section aria-labelledby={`${id}-title`} class="time">
  <div class="head">
    <h2 id={`${id}-title`}>Zeit</h2>
    <div class="actions">
      {#if project.status === "active"}
        {#if runningHere}
          <span class="running">läuft seit {formatClock(timer.elapsedSeconds)}</span>
        {:else}
          <Button onclick={toggleTimer} aria-label="Timer starten"><Play size={14} aria-hidden="true" /> Timer</Button>
        {/if}
      {/if}
      {#if project.billable}
        <Button data-variant="solid" onclick={() => (billOpen = true)} disabled={!open.length}>Buchungen abrechnen</Button>
      {/if}
    </div>
  </div>

  {#if project.status === "active"}
    <form class="entry" aria-label="Zeit erfassen" onsubmit={save}>
      <Field>
        <FieldLabel>Datum</FieldLabel>
        <DateInput locale="de-DE" bind:value={date} />
      </Field>
      <TextField
        label={byQuantity ? `Menge (${unitName})` : "Dauer"}
        bind:value={duration}
        error={durationError ?? errors.for(byQuantity ? "quantity" : "minutes")}
        placeholder={byQuantity ? "1" : "1:30"}
        inputmode="text"
      />
      {#if project.rates.length}
        <Field>
          <FieldLabel>Leistung</FieldLabel>
          <Select bind:value={service} items={project.rates.map((r) => ({ value: r.articleId, label: r.title }))}>
            <SelectTrigger><SelectValue /></SelectTrigger>
            <SelectContent>
              {#each project.rates as r (r.articleId)}<SelectItem value={r.articleId}>{r.title}</SelectItem>{/each}
            </SelectContent>
          </Select>
        </Field>
      {/if}
      <TextField label="Notiz" bind:value={note} placeholder="Was wurde gemacht?" class="note" />
      {#if project.billable}
        <label class="check">
          <Checkbox bind:checked={billable}>
            <CheckboxIndicator><Check size={14} aria-hidden="true" /></CheckboxIndicator>
          </Checkbox>
          Abrechenbar
        </label>
      {/if}
      <div class="buttons">
        {#if editing}<Button type="button" onclick={reset}>Abbrechen</Button>{/if}
        <Button type="submit" data-variant="solid" disabled={saving}>{editing ? "Speichern" : "Erfassen"}</Button>
      </div>
    </form>
  {/if}

  <table class="data" aria-label="Zeiteinträge">
    <thead>
      <tr>
        <th>Datum</th>
        {#if project.rates.length}<th>Leistung</th>{/if}
        <th>Notiz</th>
        <th class="num">Dauer</th>
        <th>Status</th>
        <th><span class="sr-only">Aktionen</span></th>
      </tr>
    </thead>
    <tbody>
      {#each entries as e (e.id)}
        <tr data-billed={e.invoiceId ? "" : undefined}>
          <td>{formatDate(e.date)}</td>
          {#if project.rates.length}<td>{e.serviceTitle ?? "–"}</td>{/if}
          <td>{e.note}</td>
          <td class="num">{e.runningSince ? "läuft" : (e.quantity ?? null) !== null ? `${formatQuantity(e.quantity!)} ${entryUnit(e)}` : formatDuration(e.minutes)}</td>
          <td>
            {#if e.invoiceId}
              <a href={`#/invoices/${e.invoiceId}`}>{status(e)}</a>
            {:else}
              <span class="status" data-status={status(e)}>{status(e)}</span>
            {/if}
          </td>
          <td class="num row-actions">
            {#if !e.invoiceId && !e.runningSince}
              <Button aria-label={`Eintrag vom ${formatDate(e.date)} bearbeiten`} onclick={() => edit(e)}><Pencil size={14} aria-hidden="true" /></Button>
              <Button aria-label={`Eintrag vom ${formatDate(e.date)} löschen`} onclick={() => remove(e)}><Trash2 size={14} aria-hidden="true" /></Button>
            {/if}
          </td>
        </tr>
      {:else}
        <tr><td colspan="6" class="empty">Noch keine Zeit erfasst.</td></tr>
      {/each}
    </tbody>
  </table>
</section>

<BillHoursDialog bind:open={billOpen} {project} {entries} />

<style>
  .time {
    margin-top: 2.5rem;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 0.75rem;
  }
  h2 {
    font-size: 1.15rem;
    margin: 0;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
  .actions :global(button) {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    white-space: nowrap;
    width: auto;
  }
  .running {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .entry {
    display: grid;
    grid-template-columns: 9rem 6rem auto 1fr auto auto;
    align-items: end;
    gap: 0.75rem;
    padding: 1rem;
    margin-bottom: 1rem;
    background: var(--paper);
    border: 1px solid var(--rule);
  }
  .check {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    padding-bottom: 0.55rem;
  }
  .buttons {
    display: flex;
    gap: 0.5rem;
  }
  .status[data-status="offen"] {
    font-weight: 600;
  }
  .status[data-status="nicht abrechenbar"] {
    color: var(--quiet);
  }
  tr[data-billed] td {
    color: var(--quiet);
  }
  .row-actions {
    white-space: nowrap;
  }
</style>
