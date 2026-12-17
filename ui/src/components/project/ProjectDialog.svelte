<script lang="ts">
  import { ArrowUp, Trash2 } from "@lucide/svelte"
  import { Button } from "@ui-sdk/svelte/button"
  import { DateInput } from "@ui-sdk/svelte/date-input"
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog"
  import { Field, FieldDescription, FieldError, FieldLabel } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import { Radio, RadioGroup } from "@ui-sdk/svelte/radio"
  import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/svelte/segmented-control"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { Switch, SwitchThumb } from "@ui-sdk/svelte/switch"
  import { useApi, type CustomValues } from "../../lib/api/client"
  import type { CustomField } from "../../lib/api/generated/CustomField"
  import CustomFieldsSection from "../custom/CustomFieldsSection.svelte"
  import { customErrors } from "../custom/values"
  import type { Article } from "../../lib/api/generated/Article"
  import type { Customer } from "../../lib/api/generated/Customer"
  import type { Project } from "../../lib/api/generated/Project"
  import { createErrors } from "../../lib/errors.svelte"
  import { formatMoney, parseDecimalDe } from "../../lib/format"
  import { PROJECT_COLORS } from "../../lib/projects"
  import { toast } from "../../lib/toast"
  import TextField from "../TextField.svelte"

  interface Props {
    open: boolean
    project: Project | null
    customerId?: string | null
    onsaved: (project: Project) => void
  }

  interface RateDraft {
    articleId: string
    title: string
    catalogPrice: string
    hourlyRate: string
  }

  let { open = $bindable(), project, customerId = null, onsaved }: Props = $props()
  const api = useApi()
  const errors = createErrors()
  const id = $props.id()

  let customers = $state<Customer[]>([])
  let catalog = $state<Article[]>([])
  let taxRates = $state<string[]>([])
  let customer = $state<string | null>(null)
  let name = $state("")
  let number = $state("")
  let color = $state("")
  let startDate = $state<string | null>(null)
  let endDate = $state<string | null>(null)
  let budgetAmount = $state("")
  let budgetHours = $state("")
  let billable = $state(true)
  let increment = $state("1")
  let includeTimeReport = $state(true)
  let notes = $state("")
  let rates = $state<RateDraft[]>([])
  let creating = $state(false)
  let newTitle = $state("")
  let newRate = $state("")
  let newTax = $state("19")
  let localErrors = $state<Record<string, string>>({})
  let saving = $state(false)
  let customFields = $state<CustomField[] | null>(null)
  let customValues = $state<CustomValues>({})

  const hourProducts = $derived(catalog.filter((a) => a.unitCode === "HUR" && !rates.some((r) => r.articleId === a.id)))
  const toInput = (v: string | null) => (v ?? "").replace(".", ",")

  $effect(() => {
    if (!open) return
    errors.clear()
    localErrors = {}
    creating = false
    customer = project?.customerId ?? customerId
    name = project?.name ?? ""
    number = project?.number ?? ""
    color = project?.color ?? ""
    startDate = project?.startDate ?? null
    endDate = project?.endDate ?? null
    budgetAmount = toInput(project?.budgetAmount ?? null)
    budgetHours = toInput(project?.budgetHours ?? null)
    billable = project?.billable ?? true
    increment = String(project?.billingIncrementMinutes ?? 1)
    includeTimeReport = project?.includeTimeReport ?? true
    notes = project?.notes ?? ""
    rates = (project?.rates ?? []).map((r) => ({
      articleId: r.articleId, title: r.title, catalogPrice: r.catalogPrice, hourlyRate: toInput(r.hourlyRate),
    }))
    customFields = null
    customValues = {}
    const current = project?.id ?? null
    void Promise.all([api.customFields("project"), current ? api.customValues("project", current) : {}]).then(([f, v]) => {
      if (!open || (project?.id ?? null) !== current) return
      customValues = v
      customFields = f
    })
    void Promise.all([api.customersList(), api.articlesList(), api.settingsGet()]).then(([c, a, s]) => {
      customers = c
      catalog = a
      taxRates = s.taxRates
      newTax = s.taxRates[0] ?? "19"
    })
  })

  function addFromCatalog(articleId: string | null) {
    const a = catalog.find((x) => x.id === articleId)
    if (!a) return
    rates.push({ articleId: a.id, title: a.title, catalogPrice: a.unitPrice, hourlyRate: "" })
  }

  function moveUp(index: number) {
    const [r] = rates.splice(index, 1)
    rates.splice(index - 1, 0, r)
  }

  async function createService() {
    const unitPrice = parseDecimalDe(newRate)
    localErrors = {}
    if (!newTitle.trim()) localErrors.newTitle = "Bezeichnung fehlt"
    if (unitPrice === null) localErrors.newRate = "Keine gültige Zahl, z. B. 95,00"
    if (unitPrice === null || !newTitle.trim()) return
    try {
      const a = await api.articlesCreate({ title: newTitle, description: "", unitCode: "HUR", unitPrice, taxRate: newTax })
      catalog = [...catalog, a]
      rates.push({ articleId: a.id, title: a.title, catalogPrice: a.unitPrice, hourlyRate: "" })
      toast("Leistung im Produktkatalog angelegt")
      creating = false
      newTitle = ""
      newRate = ""
    } catch (e) {
      errors.take(e)
    }
  }

  function optionalDecimal(field: string, value: string): string | null | undefined {
    if (!value.trim()) return null
    const v = parseDecimalDe(value)
    if (v === null) localErrors[field] = "Keine gültige Zahl"
    return v ?? undefined
  }

  async function save(event: SubmitEvent) {
    event.preventDefault()
    localErrors = {}
    const amount = optionalDecimal("budgetAmount", budgetAmount)
    const hours = optionalDecimal("budgetHours", budgetHours)
    const rateValues = rates.map((r, i) => optionalDecimal(`rate.${i}`, r.hourlyRate))
    if (!customer) localErrors.customerId = "Kunde wählen"
    if (Object.keys(localErrors).length || !customer) return
    saving = true
    try {
      const input = {
        customerId: customer, name, number, notes, color,
        status: project?.status ?? ("active" as const),
        budgetAmount: amount ?? null, budgetHours: hours ?? null,
        billingIncrementMinutes: Number(increment), billable, startDate, endDate, includeTimeReport,
        rates: rates.map((r, i) => ({ articleId: r.articleId, hourlyRate: rateValues[i] ?? null })),
        custom: customFields ? $state.snapshot(customValues) : undefined,
      }
      const saved = project ? await api.projectsUpdate(project.id, input) : await api.projectsCreate(input)
      toast(project ? "Projekt gespeichert" : "Projekt angelegt")
      open = false
      onsaved(saved)
    } catch (e) {
      errors.take(e)
    } finally {
      saving = false
    }
  }

  const err = (field: string) => localErrors[field] ?? errors.for(field)
</script>

<Dialog bind:open>
  <DialogBackdrop />
  <DialogContent class="form-dialog project-dialog">
    <DialogTitle>{project ? "Projekt bearbeiten" : "Neues Projekt"}</DialogTitle>
    <DialogDescription>Budget, Laufzeit und Leistungen. Rechnungen und Zeit ordnest du danach zu.</DialogDescription>
    <form onsubmit={save} class="dialog-form">
      {#if !project && !customerId}
        <Field invalid={err("customerId") ? true : undefined} class="wide">
          <FieldLabel>Kunde</FieldLabel>
          <Select bind:value={customer} items={customers.map((c) => ({ value: c.id, label: c.companyName || c.contactName }))}>
            <SelectTrigger><SelectValue placeholder="Kunde wählen" /></SelectTrigger>
            <SelectContent>
              {#each customers as c (c.id)}<SelectItem value={c.id}>{c.companyName || c.contactName}</SelectItem>{/each}
            </SelectContent>
          </Select>
          <FieldError>{err("customerId")}</FieldError>
        </Field>
      {/if}
      <TextField label="Name" bind:value={name} error={err("name")} placeholder="z. B. Website-Relaunch" />
      <TextField label="Projektnummer" bind:value={number} placeholder={project ? "" : "automatisch"} description={project ? "Steht auf der Rechnung und in der E-Rechnung." : "Leer lassen: nächste Nummer aus dem Nummernkreis."} />

      <div class="wide colors">
        <span class="caption" id={`${id}-color`}>Farbe</span>
        <RadioGroup aria-labelledby={`${id}-color`} value={color || null} onValueChange={(v) => v && (color = v)} class="swatches">
          {#each PROJECT_COLORS as c (c)}
            <Radio value={c} aria-label={`Farbe ${c}`}>
              {#snippet render({ props, state })}
                <button {...props} type="button" class="swatch" style:--swatch={c} data-checked={state.checked ? "" : undefined}></button>
              {/snippet}
            </Radio>
          {/each}
        </RadioGroup>
      </div>

      <Field>
        <FieldLabel>Start</FieldLabel>
        <DateInput locale="de-DE" bind:value={startDate} />
      </Field>
      <Field invalid={err("endDate") ? true : undefined}>
        <FieldLabel>Ende</FieldLabel>
        <DateInput locale="de-DE" bind:value={endDate} />
        <FieldError>{err("endDate")}</FieldError>
      </Field>

      <TextField label="Budget netto (€)" bind:value={budgetAmount} inputmode="decimal" error={err("budgetAmount")} placeholder="20.000" />
      <TextField label="Budget Stunden" bind:value={budgetHours} inputmode="decimal" error={err("budgetHours")} placeholder="120" />

      <div class="switch-row">
        <Switch bind:checked={billable} aria-labelledby={`${id}-billable`}><SwitchThumb /></Switch>
        <span id={`${id}-billable`}>Abrechenbar</span>
      </div>
      <div class="switch-row">
        <Switch bind:checked={includeTimeReport} aria-labelledby={`${id}-report`}><SwitchThumb /></Switch>
        <span id={`${id}-report`}>Stundennachweis anhängen</span>
      </div>
      {#if !billable}<p class="hint wide">Festpreis: erfasste Zeit zählt als Aufwand, landet aber nie auf einer Rechnung.</p>{/if}

      <Field class="wide">
        <FieldLabel>Abrechnungstakt</FieldLabel>
        <SegmentedControl aria-label="Abrechnungstakt" bind:value={increment as string | null}>
          <SegmentedControlIndicator />
          <SegmentedControlItem value="1">Minutengenau</SegmentedControlItem>
          <SegmentedControlItem value="5">5 Min.</SegmentedControlItem>
          <SegmentedControlItem value="15">15 Min.</SegmentedControlItem>
          <SegmentedControlItem value="30">30 Min.</SegmentedControlItem>
        </SegmentedControl>
        <FieldDescription>Jeder Zeiteintrag wird beim Abrechnen auf diesen Takt aufgerundet.</FieldDescription>
      </Field>

      <section class="wide services" aria-labelledby={`${id}-services`}>
        <h3 id={`${id}-services`}>Leistungen</h3>
        {#if rates.length}
          <ul>
            {#each rates as r, i (r.articleId)}
              <li>
                <span class="title">{r.title}{#if i === 0}<span class="std"> · Standard</span>{/if}</span>
                <span class="catalog">Katalog {formatMoney(r.catalogPrice)}/h</span>
                <Input bind:value={r.hourlyRate} inputmode="decimal" placeholder="eigener Satz" aria-label={`Projektsatz ${r.title}`} aria-invalid={err(`rate.${i}`) ? "true" : undefined} />
                {#if i > 0}<Button type="button" aria-label={`${r.title} nach oben`} onclick={() => moveUp(i)}><ArrowUp size={16} aria-hidden="true" /></Button>{/if}
                <Button type="button" aria-label={`${r.title} entfernen`} onclick={() => rates.splice(i, 1)}><Trash2 size={16} aria-hidden="true" /></Button>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="hint">Noch keine Leistungen. Ohne Leistung fragt „Stunden abrechnen“ nach dem Satz.</p>
        {/if}
        {#if errors.for("rates")}<p class="error" role="alert">{errors.for("rates")}</p>{/if}
        <div class="add">
          <Field>
            <FieldLabel>Aus Katalog übernehmen</FieldLabel>
            <Select value={null} onValueChange={(v) => addFromCatalog(v as string | null)} items={hourProducts.map((a) => ({ value: a.id, label: a.title }))}>
              <SelectTrigger><SelectValue placeholder={hourProducts.length ? "Stunden-Produkt wählen" : "keine weiteren Stunden-Produkte"} /></SelectTrigger>
              <SelectContent>
                {#each hourProducts as a (a.id)}<SelectItem value={a.id}>{a.title} · {formatMoney(a.unitPrice)}/h</SelectItem>{/each}
              </SelectContent>
            </Select>
          </Field>
          {#if !creating}<Button type="button" onclick={() => (creating = true)}>Neue Leistung</Button>{/if}
        </div>
        {#if creating}
          <div class="new-service">
            <TextField label="Bezeichnung der Leistung" bind:value={newTitle} error={localErrors.newTitle ?? errors.for("title")} />
            <TextField label="Stundensatz" bind:value={newRate} inputmode="decimal" error={localErrors.newRate ?? errors.for("unitPrice")} placeholder="95,00" />
            <Field>
              <FieldLabel>Steuersatz</FieldLabel>
              <Select bind:value={newTax} items={taxRates.map((r) => ({ value: r, label: `${r} %` }))}>
                <SelectTrigger><SelectValue /></SelectTrigger>
                <SelectContent>{#each taxRates as r (r)}<SelectItem value={r}>{r} %</SelectItem>{/each}</SelectContent>
              </Select>
            </Field>
            <p class="hint">Wird auch im Produktkatalog gespeichert.</p>
            <div class="row-actions">
              <Button type="button" onclick={() => (creating = false)}>Abbrechen</Button>
              <Button type="button" data-variant="solid" onclick={createService}>Leistung anlegen</Button>
            </div>
          </div>
        {/if}
      </section>

      <TextField label="Notizen (intern)" bind:value={notes} multiline class="wide" />
      {#if customFields}
        <CustomFieldsSection model="project" fields={customFields} bind:values={customValues} readonly={false} errors={customErrors(errors.all)} existing={project !== null} class="wide" />
      {/if}
      <div class="dialog-actions wide">
        <DialogClose type="button">Abbrechen</DialogClose>
        <Button type="submit" data-variant="solid" disabled={saving}>{project ? "Speichern" : "Projekt anlegen"}</Button>
      </div>
    </form>
  </DialogContent>
</Dialog>

<style>
  :global(.project-dialog) {
    width: min(46rem, 94vw);
    max-height: 90vh;
    overflow-y: auto;
  }
  .caption {
    display: block;
    font-size: 0.85rem;
    font-weight: 600;
    margin-bottom: 0.35rem;
  }
  .colors :global(.swatches) {
    display: flex;
    flex-direction: row;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .swatch {
    width: 1.75rem;
    height: 1.75rem;
    border: 2px solid transparent;
    background: var(--swatch);
    cursor: pointer;
    outline-offset: 2px;
  }
  .swatch[data-checked] {
    border-color: var(--ink);
    box-shadow: inset 0 0 0 2px white;
  }
  .switch-row {
    display: flex;
    align-items: center;
    gap: 0.6rem;
  }
  .hint {
    margin: 0;
    color: var(--quiet);
    font-size: 0.85rem;
  }
  .services h3 {
    font-size: 1rem;
    margin: 0.5rem 0;
  }
  .services ul {
    list-style: none;
    margin: 0 0 0.75rem;
    padding: 0;
    display: grid;
    gap: 0.4rem;
  }
  .services li {
    display: grid;
    grid-template-columns: 1fr auto 8rem auto auto;
    align-items: center;
    gap: 0.5rem;
  }
  .std,
  .catalog {
    color: var(--quiet);
    font-size: 0.85rem;
  }
  .add {
    display: flex;
    align-items: flex-end;
    gap: 0.75rem;
  }
  .add :global([data-slot="field"]) {
    flex: 1;
  }
  .new-service {
    display: grid;
    grid-template-columns: 2fr 1fr 1fr;
    gap: 0.75rem;
    margin-top: 0.75rem;
    padding: 0.75rem;
    border: 1px solid var(--rule);
  }
  .new-service .hint,
  .row-actions {
    grid-column: 1 / -1;
  }
  .row-actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
  }
  .error {
    color: var(--alert);
    margin: 0 0 0.5rem;
  }
</style>
