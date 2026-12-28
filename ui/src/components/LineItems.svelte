<script lang="ts">
  import { ArrowDown, ArrowUp, Check, Trash2 } from "@lucide/svelte"
  import { Button } from "@ui-sdk/svelte/button"
  import { Checkbox, CheckboxIndicator } from "@ui-sdk/svelte/checkbox"
  import { Field, FieldError } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import { Menu, MenuContent, MenuItem, MenuTrigger } from "@ui-sdk/svelte/menu"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { Textarea } from "@ui-sdk/svelte/textarea"
  import type { Article } from "../lib/api/generated/Article"
  import type { Settings } from "../lib/api/generated/Settings"
  import type { createErrors } from "../lib/errors.svelte"
  import { formatMoney } from "../lib/format"
  import type { LineDraft, ParsedLine } from "../lib/lineDraft"

  interface Props {
    lines: LineDraft[]
    settings: Settings
    products: Article[]
    readOnly: boolean
    nets: Record<number, string>
    parsed: ParsedLine[]
    errors: ReturnType<typeof createErrors>
    newKey: () => number
    /// Angebote: Überschriften, Textblöcke und optionale Positionen.
    allowKinds?: boolean
  }

  let { lines = $bindable(), settings, products, readOnly, nets, parsed, errors, newKey, allowKinds = false }: Props = $props()
  const toInput = (v: string) => v.replace(".", ",")

  // Positionsnummern zählen nur Positionen mit Preis, wie im PDF.
  const numbers = $derived.by(() => {
    let n = 0
    return lines.map((l) => (l.kind === "item" ? ++n : 0))
  })

  const blank = (kind: LineDraft["kind"]): LineDraft => ({
    key: newKey(), kind, optional: false, articleId: null, title: "", description: "", quantity: kind === "item" ? "1" : "0",
    unitCode: "HUR", unitPrice: kind === "item" ? "" : "0", taxRate: settings.taxRates[0] ?? "19", timeEntryIds: [], offerLineId: null,
  })

  function addProduct(productId: unknown) {
    const p = products.find((x) => x.id === productId)
    if (!p) return
    lines.push({
      ...blank("item"), articleId: p.id, title: p.title, description: p.description, unitCode: p.unitCode,
      unitPrice: toInput(p.unitPrice), taxRate: p.taxRate,
    })
  }

  function move(index: number, delta: number) {
    const [line] = lines.splice(index, 1)
    lines.splice(index + delta, 0, line)
  }

  const label = (i: number) => (lines[i].kind === "item" ? `Position ${numbers[i]}` : lines[i].kind === "heading" ? `Überschrift ${i + 1}` : `Textblock ${i + 1}`)
</script>

<table class="lines" aria-label="Positionen">
  <colgroup>
    <col />
    <col style="width: 4.5rem" />
    <col style="width: 7rem" />
    <col style="width: 6.5rem" />
    <col style="width: 5.75rem" />
    <col style="width: 6rem" />
    <col style="width: 6.25rem" />
  </colgroup>
  <thead>
    <tr>
      <th>Bezeichnung</th>
      <th class="num">Menge</th>
      <th>Einheit</th>
      <th class="num">Einzelpreis €</th>
      <th>USt</th>
      <th class="num">Gesamt €</th>
      <th><span class="sr-only">Aktionen</span></th>
    </tr>
  </thead>
  <tbody>
    {#each lines as line, i (line.key)}
      {@const n = numbers[i]}
      <tr data-kind={line.kind}>
        {#if line.kind === "item"}
          <td>
            <Textarea rows={1} autoResize aria-label={`Bezeichnung Position ${n}`} bind:value={line.title} disabled={readOnly} />
            <Textarea rows={1} autoResize aria-label={`Beschreibung Position ${n}`} placeholder="Beschreibung (optional)" bind:value={line.description} disabled={readOnly} class="desc" />
            {#if allowKinds}
              <label class="optional">
                <Checkbox bind:checked={line.optional} disabled={readOnly} aria-label={`Position ${n} optional`}>
                  <CheckboxIndicator><Check size={12} aria-hidden="true" /></CheckboxIndicator>
                </Checkbox>
                optional
              </label>
            {/if}
          </td>
          <td class="num">
            <Field invalid={parsed[i]?.quantity === null || errors.for(`lines.${i}.quantity`) ? true : undefined}>
              <Input aria-label={`Menge Position ${n}`} inputmode="decimal" bind:value={line.quantity} disabled={readOnly} readonly={line.timeEntryIds.length > 0} class="narrow" />
              {#if line.timeEntryIds.length}<span class="from-time">{line.quantityLocked ? "fest beim Abrechnen" : "aus Buchungen"}</span>{/if}
              {#if parsed[i]?.quantity === null}<FieldError match>Keine gültige Zahl</FieldError>
              {:else if errors.for(`lines.${i}.quantity`)}<FieldError match>{errors.for(`lines.${i}.quantity`)}</FieldError>{/if}
            </Field>
          </td>
          <td>
            <Select bind:value={line.unitCode} disabled={readOnly || line.timeEntryIds.length > 0} items={settings.units.map((u) => ({ value: u.code, label: u.label }))}>
              <SelectTrigger aria-label={`Einheit Position ${n}`}><SelectValue /></SelectTrigger>
              <SelectContent>
                {#each settings.units as u (u.code)}<SelectItem value={u.code}>{u.label}</SelectItem>{/each}
              </SelectContent>
            </Select>
          </td>
          <td class="num">
            <Field invalid={parsed[i]?.unitPrice === null || errors.for(`lines.${i}.unitPrice`) ? true : undefined}>
              <Input aria-label={`Einzelpreis Position ${n}`} inputmode="decimal" bind:value={line.unitPrice} disabled={readOnly} class="narrow" />
              {#if parsed[i]?.unitPrice === null}<FieldError match>{line.unitPrice.trim() === "" ? "Preis fehlt" : "Keine gültige Zahl"}</FieldError>
              {:else if errors.for(`lines.${i}.unitPrice`)}<FieldError match>{errors.for(`lines.${i}.unitPrice`)}</FieldError>{/if}
            </Field>
          </td>
          <td>
            <Select bind:value={line.taxRate} disabled={readOnly} items={settings.taxRates.map((r) => ({ value: r, label: `${r} %` }))}>
              <SelectTrigger aria-label={`Steuersatz Position ${n}`}><SelectValue /></SelectTrigger>
              <SelectContent>
                {#each settings.taxRates as r (r)}<SelectItem value={r}>{r} %</SelectItem>{/each}
              </SelectContent>
            </Select>
          </td>
          <td class="num">
            {#if nets[line.key]}{line.optional ? `(${formatMoney(nets[line.key]).replace(/\s?€/, "")})` : formatMoney(nets[line.key]).replace(/\s?€/, "")}{:else}—{/if}
          </td>
        {:else}
          <td colspan="6">
            {#if line.kind === "heading"}
              <Input aria-label={`${label(i)} Text`} bind:value={line.title} disabled={readOnly} class="heading" placeholder="Überschrift" />
            {:else}
              <Textarea rows={1} autoResize aria-label={`${label(i)} Text`} bind:value={line.title} disabled={readOnly} placeholder="Text" />
              <Textarea rows={1} autoResize aria-label={`${label(i)} Zusatz`} placeholder="weiterer Text (optional)" bind:value={line.description} disabled={readOnly} class="desc" />
            {/if}
          </td>
        {/if}
        <td class="row-actions">
          {#if !readOnly}
            <Button aria-label={`${label(i)} nach oben`} disabled={i === 0} onclick={() => move(i, -1)}><ArrowUp aria-hidden="true" size={16} /></Button>
            <Button aria-label={`${label(i)} nach unten`} disabled={i === lines.length - 1} onclick={() => move(i, 1)}><ArrowDown aria-hidden="true" size={16} /></Button>
            <Button aria-label={`${label(i)} entfernen`} onclick={() => lines.splice(i, 1)}><Trash2 aria-hidden="true" size={16} /></Button>
          {/if}
        </td>
      </tr>
    {/each}
  </tbody>
</table>
{#if errors.for("lines")}<p class="error">{errors.for("lines")}</p>{/if}
{#if !readOnly}
  <div class="add-row">
    <Menu onAction={addProduct}>
      <MenuTrigger data-variant="solid">Produkt hinzufügen</MenuTrigger>
      <MenuContent>
        {#each products as p (p.id)}
          <MenuItem value={p.id}>{p.title} · {formatMoney(p.unitPrice)}</MenuItem>
        {:else}
          <MenuItem value="" disabled>Noch keine Produkte angelegt</MenuItem>
        {/each}
      </MenuContent>
    </Menu>
    <Button onclick={() => lines.push(blank("item"))}>Position hinzufügen</Button>
    {#if allowKinds}
      <Button onclick={() => lines.push(blank("heading"))}>Überschrift</Button>
      <Button onclick={() => lines.push(blank("text"))}>Textblock</Button>
    {/if}
  </div>
{/if}

<style>
  .lines {
    width: 100%;
    border-collapse: collapse;
    table-layout: fixed;
  }
  .lines thead th {
    border-bottom: var(--frame);
    text-transform: uppercase;
    letter-spacing: 0.08em;
    font-size: 0.7rem;
  }
  .lines :global(input),
  .lines :global(textarea),
  .lines :global([data-slot="select-trigger"]) {
    width: 100%;
    box-sizing: border-box;
    min-width: 0;
  }
  .lines th {
    text-align: start;
    font-size: 0.8rem;
    color: var(--ui-muted-foreground);
    font-weight: 600;
    padding: 0.3rem;
  }
  .lines td {
    padding: 0.3rem;
    vertical-align: top;
    border-bottom: 1px solid var(--ui-border);
  }
  .lines .num {
    text-align: end;
    font-variant-numeric: tabular-nums;
  }
  .lines :global(textarea) {
    display: block;
    min-height: 2rem;
    resize: none;
    padding-block: 0.25rem;
  }
  .lines :global(.narrow) {
    text-align: end;
  }
  .lines :global(.desc) {
    margin-top: 0.3rem;
    font-size: 0.85rem;
  }
  .lines :global(.heading) {
    font-weight: 700;
  }
  tr[data-kind="text"] td {
    color: var(--quiet);
  }
  .optional {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    margin-top: 0.35rem;
    font-size: 0.8rem;
    color: var(--quiet);
  }
  .row-actions {
    white-space: nowrap;
  }
  .row-actions :global([data-slot="button"]) {
    width: calc(var(--ui-spacing) * 6.5);
    height: calc(var(--ui-spacing) * 6.5);
    padding: 0;
  }
  .from-time {
    display: block;
    font-size: 0.72rem;
    color: var(--quiet);
    white-space: nowrap;
  }
  .error {
    color: var(--ui-destructive);
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
  .add-row {
    display: flex;
    gap: 0.5rem;
  }
</style>
