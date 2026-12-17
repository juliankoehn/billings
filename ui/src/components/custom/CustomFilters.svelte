<script lang="ts">
  import { Check, X } from "@lucide/svelte"
  import { Button } from "@ui-sdk/svelte/button"
  import { Checkbox, CheckboxIndicator } from "@ui-sdk/svelte/checkbox"
  import {
    Combobox,
    ComboboxContent,
    ComboboxEmpty,
    ComboboxInput,
    ComboboxItem,
    ComboboxLabel,
    ComboboxList,
  } from "@ui-sdk/svelte/combobox"
  import { DateInput } from "@ui-sdk/svelte/date-input"
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog"
  import { Field, FieldLabel } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import type { FilterOp } from "../../lib/api/generated/FilterOp"
  import { describeFilter, FILTER_KIND_LABEL, filterKind } from "../../lib/customColumns"
  import type { CustomList } from "../../lib/customList.svelte"
  import { parseDecimalDe } from "../../lib/format"

  interface Props {
    custom: CustomList
  }

  const { custom }: Props = $props()
  let open = $state(false)
  let fieldId = $state<string | null>(null)
  /** `value` = Wertfilter des Typs, sonst leer/nicht leer. */
  let condition = $state<string | null>("value")
  let text = $state("")
  let from = $state<string | null>(null)
  let to = $state<string | null>(null)
  let flag = $state<string | null>("true")
  let chosen = $state<string[]>([])
  let target = $state<string | null>(null)
  let problem = $state("")

  const field = $derived(custom.active.find((f) => f.id === fieldId) ?? null)
  const kind = $derived(field ? filterKind(field) : null)
  const links = $derived(field?.linkModel ? (custom.lookups[field.linkModel] ?? []) : [])
  const fieldItems = $derived(custom.active.map((f) => ({ value: f.id, label: f.label })))
  const conditionItems = $derived([
    ...(kind ? [{ value: "value", label: FILTER_KIND_LABEL[kind] }] : []),
    { value: "empty", label: "ist leer" },
    { value: "filled", label: "ist nicht leer" },
  ])
  const flagItems = [
    { value: "true", label: "Ja" },
    { value: "false", label: "Nein" },
  ]

  function reset(id: string | null) {
    fieldId = id
    const f = custom.active.find((x) => x.id === id)
    condition = f && filterKind(f) ? "value" : "empty"
    text = ""
    from = null
    to = null
    flag = "true"
    chosen = []
    target = null
    problem = ""
  }

  function start() {
    reset(custom.active[0]?.id ?? null)
    open = true
  }

  /** Baut die Filteroperation; `string` = Hinweis, was fehlt. */
  function build(): FilterOp | string {
    if (!field) return "Bitte ein Feld wählen."
    if (condition === "empty") return { op: "empty", value: true }
    if (condition === "filled") return { op: "empty", value: false }
    switch (kind) {
      case "contains":
        return text.trim() ? { op: "contains", value: text.trim() } : "Bitte einen Suchtext eingeben."
      case "range": {
        if (field.fieldType === "date") {
          return from || to ? { op: "range", value: { from: from || null, to: to || null } } : "Bitte mindestens eine Grenze angeben."
        }
        const lo = from?.trim() ? parseDecimalDe(from) : null
        const hi = to?.trim() ? parseDecimalDe(to) : null
        if ((from?.trim() && lo === null) || (to?.trim() && hi === null)) return "Bitte gültige Zahlen eingeben, z. B. 1,5."
        return lo !== null || hi !== null ? { op: "range", value: { from: lo, to: hi } } : "Bitte mindestens eine Grenze angeben."
      }
      case "is":
        return { op: "is", value: flag === "true" }
      case "anyOf":
        return chosen.length ? { op: "anyOf", value: chosen } : "Bitte mindestens eine Option wählen."
      case "linkIs":
        return target ? { op: "linkIs", value: target } : "Bitte einen Datensatz wählen."
      default:
        return "Für dieses Feld gibt es nur leer/nicht leer."
    }
  }

  async function apply() {
    const op = build()
    if (typeof op === "string") {
      problem = op
      return
    }
    open = false
    await custom.addFilter({ fieldId: field!.id, op })
  }

  const statusLabel = $derived.by(() => {
    const chosen = custom.statuses.filter((st) => custom.statusIds.includes(st.id))
    return chosen.length ? `Status ist ${chosen.map((st) => st.label).join(" oder ")}` : ""
  })
  const tagLabel = $derived.by(() => {
    const chosen = custom.tags.filter((t) => custom.tagIds.includes(t.id))
    return chosen.length ? `Tags: ${chosen.map((t) => t.label).join(" oder ")}` : ""
  })

  const label = (index: number) => {
    const fl = custom.filters[index]
    const f = custom.fields.find((x) => x.id === fl.fieldId)
    return f ? describeFilter(f, fl, custom.lookups) : "Filter"
  }
</script>

{#if custom.active.length}<Button onclick={start}>Filter</Button>{/if}

{#if custom.filters.length || statusLabel || tagLabel}
  <ul class="chips" aria-label="Aktive Filter">
    {#if statusLabel}
      <li class="chip">
        <span>{statusLabel}</span>
        <button type="button" aria-label={`Filter entfernen: ${statusLabel}`} onclick={() => custom.setStatusFilter([])}>
          <X size={14} aria-hidden="true" />
        </button>
      </li>
    {/if}
    {#if tagLabel}
      <li class="chip">
        <span>{tagLabel}</span>
        <button type="button" aria-label={`Filter entfernen: ${tagLabel}`} onclick={() => custom.setTagFilter([])}>
          <X size={14} aria-hidden="true" />
        </button>
      </li>
    {/if}
    {#each custom.filters as _, i (i)}
      <li class="chip">
        <span>{label(i)}</span>
        <button type="button" aria-label={`Filter entfernen: ${label(i)}`} onclick={() => custom.removeFilter(i)}>
          <X size={14} aria-hidden="true" />
        </button>
      </li>
    {/each}
  </ul>
{/if}

<Dialog bind:open>
  <DialogBackdrop />
  <DialogContent class="form-dialog">
    <DialogTitle>Filter hinzufügen</DialogTitle>
    <DialogDescription>Zeigt nur Einträge, deren eigenes Feld passt. Mehrere Filter gelten zusammen.</DialogDescription>
    <div class="form">
      <Field>
        <FieldLabel>Feld</FieldLabel>
        <Select value={fieldId} onValueChange={(v) => reset(v as string | null)} items={fieldItems}>
          <SelectTrigger><SelectValue placeholder="Feld wählen" /></SelectTrigger>
          <SelectContent>
            {#each custom.active as f (f.id)}<SelectItem value={f.id}>{f.label}</SelectItem>{/each}
          </SelectContent>
        </Select>
      </Field>
      {#if field}
        <Field>
          <FieldLabel>Bedingung</FieldLabel>
          <Select bind:value={condition} items={conditionItems}>
            <SelectTrigger><SelectValue /></SelectTrigger>
            <SelectContent>
              {#each conditionItems as c (c.value)}<SelectItem value={c.value}>{c.label}</SelectItem>{/each}
            </SelectContent>
          </Select>
        </Field>
        {#if condition === "value"}
          {#if kind === "contains"}
            <Field>
              <FieldLabel>enthält</FieldLabel>
              <Input bind:value={text} autocomplete="off" />
            </Field>
          {:else if kind === "range" && field.fieldType === "date"}
            <div class="range">
              <Field>
                <FieldLabel>von</FieldLabel>
                <DateInput locale="de-DE" bind:value={from} />
              </Field>
              <Field>
                <FieldLabel>bis</FieldLabel>
                <DateInput locale="de-DE" bind:value={to} />
              </Field>
            </div>
          {:else if kind === "range"}
            <div class="range">
              <Field>
                <FieldLabel>von</FieldLabel>
                <Input value={from ?? ""} oninput={(e) => (from = e.currentTarget.value)} inputmode="decimal" autocomplete="off" />
              </Field>
              <Field>
                <FieldLabel>bis</FieldLabel>
                <Input value={to ?? ""} oninput={(e) => (to = e.currentTarget.value)} inputmode="decimal" autocomplete="off" />
              </Field>
            </div>
          {:else if kind === "is"}
            <Field>
              <FieldLabel>Wert</FieldLabel>
              <Select bind:value={flag} items={flagItems}>
                <SelectTrigger><SelectValue /></SelectTrigger>
                <SelectContent>
                  {#each flagItems as c (c.value)}<SelectItem value={c.value}>{c.label}</SelectItem>{/each}
                </SelectContent>
              </Select>
            </Field>
          {:else if kind === "anyOf"}
            <fieldset class="options">
              <legend>ist eine von</legend>
              {#each field.options as o (o.id)}
                <label>
                  <Checkbox
                    checked={chosen.includes(o.id)}
                    onCheckedChange={(on) => (chosen = on === true ? [...chosen, o.id] : chosen.filter((c) => c !== o.id))}
                  >
                    <CheckboxIndicator><Check size={14} aria-hidden="true" /></CheckboxIndicator>
                  </Checkbox>
                  {o.label}
                </label>
              {/each}
            </fieldset>
          {:else if kind === "linkIs"}
            <Combobox bind:value={target} items={links}>
              <ComboboxLabel>ist</ComboboxLabel>
              <ComboboxInput placeholder="Suchen…" />
              <ComboboxContent>
                <ComboboxEmpty>Nichts gefunden.</ComboboxEmpty>
                <ComboboxList>
                  {#each links as l (l.value)}<ComboboxItem value={l.value} label={l.label}>{l.label}</ComboboxItem>{/each}
                </ComboboxList>
              </ComboboxContent>
            </Combobox>
          {/if}
        {/if}
      {/if}
      {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
    </div>
    <div class="dialog-actions">
      <DialogClose>Abbrechen</DialogClose>
      <Button data-variant="solid" onclick={apply}>Filter anwenden</Button>
    </div>
  </DialogContent>
</Dialog>

<style>
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    padding: 0.15rem 0.25rem 0.15rem 0.55rem;
    border: 1px solid var(--rule);
    font-size: 0.85rem;
  }
  .chip button {
    display: inline-flex;
    padding: 0.15rem;
    border: 0;
    background: transparent;
    color: inherit;
    cursor: pointer;
  }
  .form {
    display: grid;
    gap: 0.75rem;
    margin-bottom: 1rem;
  }
  .range {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.75rem;
  }
  .options {
    display: grid;
    gap: 0.4rem;
    margin: 0;
    padding: 0;
    border: 0;
  }
  .options label {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
  .problem {
    margin: 0;
    color: var(--alert);
  }
</style>
