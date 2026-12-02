<script lang="ts">
  import { Check } from "@lucide/svelte"
  import { Button } from "@ui-sdk/svelte/button"
  import { Checkbox, CheckboxIndicator } from "@ui-sdk/svelte/checkbox"
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog"
  import { Field, FieldLabel } from "@ui-sdk/svelte/field"
  import { Radio, RadioGroup, RadioIndicator } from "@ui-sdk/svelte/radio"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { Switch, SwitchThumb } from "@ui-sdk/svelte/switch"
  import { useApi } from "../../lib/api/client"
  import type { BillGrouping } from "../../lib/api/generated/BillGrouping"
  import type { InvoiceSummary } from "../../lib/api/generated/InvoiceSummary"
  import type { Project } from "../../lib/api/generated/Project"
  import type { TimeEntry } from "../../lib/api/generated/TimeEntry"
  import { formatDuration } from "../../lib/duration"
  import { createErrors } from "../../lib/errors.svelte"
  import { formatDate, formatMoney, parseDecimalDe } from "../../lib/format"
  import { useRouter } from "../../lib/router.svelte"
  import { toast } from "../../lib/toast"
  import TextField from "../TextField.svelte"

  interface Props {
    open: boolean
    project: Project
    entries: TimeEntry[]
  }

  let { open = $bindable(), project, entries }: Props = $props()
  const api = useApi()
  const router = useRouter()
  const errors = createErrors()
  const id = $props.id()

  const billable = $derived(entries.filter((e) => e.billable && !e.invoiceId && !e.runningSince))
  let chosen = $state<string[]>([])
  let grouping = $state<BillGrouping>("perDay")
  let target = $state<string>("new")
  let drafts = $state<InvoiceSummary[]>([])
  let timeReport = $state(true)
  let title = $state("Stunden")
  let rate = $state("")
  let busy = $state(false)

  $effect(() => {
    if (!open) return
    errors.clear()
    chosen = billable.map((e) => e.id)
    grouping = "perDay"
    target = "new"
    timeReport = project.includeTimeReport
    void api.invoicesList("draft").then((list) => (drafts = list.filter((d) => d.projectId === project.id)))
  })

  const rateFor = (e: TimeEntry) =>
    Number((project.rates.find((r) => r.articleId === e.articleId) ?? project.rates[0])?.effectiveRate ?? parseDecimalDe(rate) ?? 0)
  const step = (m: number) => Math.ceil(m / project.billingIncrementMinutes) * project.billingIncrementMinutes
  const selected = $derived(billable.filter((e) => chosen.includes(e.id)))
  const minutes = $derived(selected.reduce((s, e) => s + step(e.minutes), 0))
  const net = $derived(selected.reduce((s, e) => s + (step(e.minutes) / 60) * rateFor(e), 0))

  function toggle(entryId: string, on: boolean) {
    chosen = on ? [...chosen, entryId] : chosen.filter((c) => c !== entryId)
  }

  async function bill() {
    errors.clear()
    const unitPrice = project.rates.length ? null : parseDecimalDe(rate)
    busy = true
    try {
      const inv = await api.timeBill({
        projectId: project.id,
        entryIds: selected.map((e) => e.id),
        grouping,
        draftId: target === "new" ? null : target,
        title: project.rates.length ? null : title,
        unitPrice,
        taxRate: null,
        timeReport,
      })
      toast("Stunden abgerechnet", { description: "Der Entwurf ist geöffnet." })
      open = false
      router.navigate(`#/invoices/${inv.id}`)
    } catch (e) {
      errors.take(e)
    } finally {
      busy = false
    }
  }
</script>

<Dialog bind:open>
  <DialogBackdrop />
  <DialogContent class="form-dialog bill-dialog">
    <DialogTitle>Stunden abrechnen</DialogTitle>
    <DialogDescription>
      Ausgewählte Zeit wird zu Rechnungspositionen. Jeder Eintrag wird auf {project.billingIncrementMinutes === 1 ? "volle Minuten" : `${project.billingIncrementMinutes} Minuten`} aufgerundet.
    </DialogDescription>

    {#if billable.length}
      <ul class="entries">
        {#each billable as e (e.id)}
          <li>
            <label>
              <Checkbox checked={chosen.includes(e.id)} onCheckedChange={(on) => toggle(e.id, on === true)}>
                <CheckboxIndicator><Check size={14} aria-hidden="true" /></CheckboxIndicator>
              </Checkbox>
              <span>{formatDate(e.date)}</span>
              <span class="note">{e.serviceTitle ? `${e.serviceTitle} · ` : ""}{e.note || "ohne Notiz"}</span>
              <span class="num">{formatDuration(e.minutes)}</span>
            </label>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="empty">Keine offene, abrechenbare Zeit.</p>
    {/if}
    {#if errors.for("entryIds")}<p class="error" role="alert">{errors.for("entryIds")}</p>{/if}

    <div class="options">
      <div>
        <span class="caption" id={`${id}-group`}>Positionen</span>
        <RadioGroup aria-labelledby={`${id}-group`} value={grouping} onValueChange={(v) => v && (grouping = v as BillGrouping)} class="choices">
          <label class="choice"><Radio value="perEntry"><RadioIndicator /></Radio> Je Eintrag</label>
          <label class="choice"><Radio value="perDay"><RadioIndicator /></Radio> Je Tag</label>
          <label class="choice"><Radio value="single"><RadioIndicator /></Radio> Eine Position</label>
        </RadioGroup>
      </div>
      <Field>
        <FieldLabel>Ziel</FieldLabel>
        <Select bind:value={target} items={[{ value: "new", label: "Neue Rechnung" }, ...drafts.map((d) => ({ value: d.id, label: `Entwurf vom ${formatDate(d.invoiceDate)}` }))]}>
          <SelectTrigger><SelectValue /></SelectTrigger>
          <SelectContent>
            <SelectItem value="new">Neue Rechnung</SelectItem>
            {#each drafts as d (d.id)}<SelectItem value={d.id}>Entwurf vom {formatDate(d.invoiceDate)}</SelectItem>{/each}
          </SelectContent>
        </Select>
      </Field>
      {#if !project.rates.length}
        <TextField label="Bezeichnung" bind:value={title} />
        <TextField label="Stundensatz netto" bind:value={rate} inputmode="decimal" error={errors.for("unitPrice")} placeholder="95,00" />
      {/if}
      <div class="switch-row">
        <Switch bind:checked={timeReport} aria-labelledby={`${id}-report`}><SwitchThumb /></Switch>
        <span id={`${id}-report`}>Stundennachweis anhängen</span>
      </div>
    </div>

    <p class="sum" aria-live="polite">{formatDuration(minutes)} · {formatMoney(String(net))} netto</p>

    <div class="dialog-actions">
      <DialogClose type="button">Abbrechen</DialogClose>
      <Button type="button" data-variant="solid" disabled={busy || !selected.length} onclick={bill}>Abrechnen</Button>
    </div>
  </DialogContent>
</Dialog>

<style>
  :global(.bill-dialog) {
    width: min(40rem, 94vw);
  }
  .entries {
    list-style: none;
    margin: 0 0 1rem;
    padding: 0;
    max-height: 40vh;
    overflow-y: auto;
  }
  .entries label {
    display: grid;
    grid-template-columns: auto 6rem 1fr auto;
    gap: 0.75rem;
    align-items: center;
    padding: 0.4rem 0;
    border-bottom: 1px solid var(--rule-soft);
    cursor: pointer;
  }
  .note {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .num {
    font-variant-numeric: tabular-nums;
  }
  .options {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 1rem;
  }
  .caption {
    display: block;
    font-size: 0.85rem;
    font-weight: 600;
    margin-bottom: 0.35rem;
  }
  .options :global(.choices) {
    display: grid;
    gap: 0.35rem;
  }
  .choice,
  .switch-row {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
  .sum {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    margin: 1rem 0 0;
  }
  .empty {
    color: var(--quiet);
  }
  .error {
    color: var(--alert);
  }
</style>
