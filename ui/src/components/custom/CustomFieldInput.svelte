<script lang="ts">
  import {
    Combobox,
    ComboboxClear,
    ComboboxContent,
    ComboboxEmpty,
    ComboboxInput,
    ComboboxItem,
    ComboboxLabel,
    ComboboxList,
  } from "@ui-sdk/svelte/combobox"
  import { DateInput } from "@ui-sdk/svelte/date-input"
  import { Field, FieldError, FieldLabel } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import { Select, SelectClear, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { Switch, SwitchThumb } from "@ui-sdk/svelte/switch"
  import { Textarea } from "@ui-sdk/svelte/textarea"
  import { untrack } from "svelte"
  import type { CustomField } from "../../lib/api/generated/CustomField"
  import type { CustomValue } from "../../lib/api/generated/CustomValue"
  import { parseDecimalDe } from "../../lib/format"
  import type { LinkTarget } from "./values"
  import { isEmpty } from "./values"

  interface Props {
    field: CustomField
    value: CustomValue | undefined
    onchange: (value: CustomValue | undefined) => void
    error?: string
    showMissing?: boolean
    links?: LinkTarget[]
  }

  const { field, value, onchange, error, showMissing = false, links = [] }: Props = $props()
  const id = $props.id()

  const message = $derived(error ?? (showMissing && field.required && isEmpty(value) ? "fehlt" : undefined))
  const invalid = $derived(message ? true : undefined)
  const required = $derived(field.required ? "true" : undefined)

  const text = (v: string): CustomValue | undefined => (v.trim() ? { type: "text", value: v } : undefined)
  // Unlesbare Eingaben gehen roh an den Core; seine Meldung erscheint dann am Feld.
  const number = (v: string): CustomValue | undefined => (v.trim() ? { type: "number", value: parseDecimalDe(v) ?? v } : undefined)

  const numberShown = (v: CustomValue | undefined) => (v?.type === "number" ? v.value.replace(".", ",") : "")
  let numberText = $state(untrack(() => numberShown(value)))
  $effect(() => {
    const v = value
    untrack(() => {
      if (JSON.stringify(number(numberText)) !== JSON.stringify(v)) numberText = numberShown(v)
    })
  })

  const options = $derived(
    field.options.filter((o) => !o.hidden || (value?.type === "option" ? value.value === o.id : value?.type === "options" && value.value.includes(o.id))),
  )
  const optionItems = $derived(options.map((o) => ({ value: o.id, label: o.label })))
  const inputmode = $derived(
    field.fieldType === "email" ? "email" : field.fieldType === "phone" ? "tel" : field.fieldType === "url" ? "url" : undefined,
  )
</script>

{#snippet label()}
  {field.label}{#if field.required}<span class="required" aria-hidden="true">&nbsp;*</span>{/if}
{/snippet}

{#snippet problem()}
  {#if message}<FieldError match>{message}</FieldError>{/if}
{/snippet}

{#if field.fieldType === "boolean"}
  <Field {invalid}>
    <div class="switch-row">
      <Switch
        checked={value?.type === "bool" && value.value}
        onCheckedChange={(checked) => onchange({ type: "bool", value: checked })}
        aria-labelledby={`${id}-label`}
        aria-required={required}
      ><SwitchThumb /></Switch>
      <span id={`${id}-label`}>{@render label()}</span>
    </div>
    {@render problem()}
  </Field>
{:else if field.fieldType === "link"}
  <Field {invalid}>
    <Combobox
      value={value?.type === "link" ? value.value : null}
      onValueChange={(v) => onchange(v ? { type: "link", value: v as string } : undefined)}
      items={links}
    >
      <ComboboxLabel>{@render label()}</ComboboxLabel>
      <div class="link-row">
        <ComboboxInput placeholder="Suchen…" aria-required={required} />
        {#if value}<ComboboxClear aria-label={`${field.label} leeren`}>×</ComboboxClear>{/if}
      </div>
      <ComboboxContent>
        <ComboboxEmpty>Nichts gefunden.</ComboboxEmpty>
        <ComboboxList>
          {#each links as l (l.value)}<ComboboxItem value={l.value} label={l.label}>{l.label}</ComboboxItem>{/each}
        </ComboboxList>
      </ComboboxContent>
    </Combobox>
    {@render problem()}
  </Field>
{:else}
  <Field {invalid} class={field.fieldType === "longText" ? "wide" : undefined}>
    <FieldLabel>{@render label()}</FieldLabel>
    {#if field.fieldType === "longText"}
      <Textarea value={value?.type === "text" ? value.value : ""} oninput={(e) => onchange(text(e.currentTarget.value))} aria-required={required} />
    {:else if field.fieldType === "number" || field.fieldType === "amount"}
      <Input
        bind:value={numberText}
        oninput={() => onchange(number(numberText))}
        inputmode="decimal"
        autocomplete="off"
        placeholder={field.fieldType === "amount" ? "0,00" : undefined}
        aria-required={required}
      />
    {:else if field.fieldType === "date"}
      <DateInput
        locale="de-DE"
        value={value?.type === "date" ? value.value : null}
        onValueChange={(v) => onchange(v ? { type: "date", value: v } : undefined)}
        aria-required={required}
      />
    {:else if field.fieldType === "select"}
      <Select
        value={value?.type === "option" ? value.value : null}
        onValueChange={(v) => onchange(v ? { type: "option", value: v as string } : undefined)}
        items={optionItems}
      >
        <div class="select-row">
          <SelectTrigger aria-required={required}><SelectValue placeholder="Keine Auswahl" /></SelectTrigger>
          {#if value}<SelectClear aria-label={`${field.label} leeren`}>×</SelectClear>{/if}
        </div>
        <SelectContent>
          {#each options as o (o.id)}<SelectItem value={o.id}>{o.label}</SelectItem>{/each}
        </SelectContent>
      </Select>
    {:else if field.fieldType === "multiSelect"}
      <Select
        multiple
        value={value?.type === "options" ? value.value : []}
        onValueChange={(v) => onchange((v as string[]).length ? { type: "options", value: v as string[] } : undefined)}
        items={optionItems}
      >
        <SelectTrigger aria-required={required}><SelectValue placeholder="Keine Auswahl" /></SelectTrigger>
        <SelectContent>
          {#each options as o (o.id)}<SelectItem value={o.id}>{o.label}</SelectItem>{/each}
        </SelectContent>
      </Select>
    {:else}
      <Input
        value={value?.type === "text" ? value.value : ""}
        oninput={(e) => onchange(text(e.currentTarget.value))}
        {inputmode}
        autocomplete="off"
        aria-required={required}
      />
    {/if}
    {@render problem()}
  </Field>
{/if}

<style>
  .required {
    color: var(--ui-destructive);
  }
  .switch-row,
  .link-row,
  .select-row {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
  .link-row :global([data-slot="combobox-input"]),
  .select-row :global([data-slot="select-trigger"]) {
    flex: 1;
  }
</style>
