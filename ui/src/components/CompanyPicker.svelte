<script lang="ts">
  import { ChevronDownIcon, PlusIcon } from "@lucide/svelte"
  import {
    Combobox,
    ComboboxClear,
    ComboboxContent,
    ComboboxCreate,
    ComboboxEmpty,
    ComboboxInput,
    ComboboxItem,
    ComboboxLabel,
    ComboboxList,
    ComboboxTrigger,
  } from "@ui-sdk/svelte/combobox"
  import { Field, FieldError } from "@ui-sdk/svelte/field"
  import { tick } from "svelte"
  import type { Customer } from "../lib/api/generated/Customer"

  interface Props {
    companyId: string | null
    companies: Customer[]
    /** Öffnet das Anlegen einer Firma mit dem getippten Namen. */
    oncreate: (name: string) => void
    label?: string
    disabled?: boolean
    error?: string
  }

  let { companyId = $bindable(), companies, oncreate, label = "Firma", disabled = false, error }: Props = $props()

  const items = $derived(companies.map((c) => ({ value: c.id, label: c.companyName })))
  const labelOf = (id: string | null) => (id ? (companies.find((c) => c.id === id)?.companyName ?? "") : "")
  let query = $state("")
  $effect(() => {
    query = labelOf(companyId)
  })
</script>

<Field invalid={error ? true : undefined}>
  <Combobox
    value={companyId}
    onValueChange={(v) => (companyId = (v as string | null) ?? null)}
    bind:query
    {items}
    autoHighlight
    {disabled}
    onOpenChange={(open) => {
      if (!open) void tick().then(() => (query = labelOf(companyId)))
    }}
  >
    <ComboboxLabel>{label}</ComboboxLabel>
    <div class="picker-row">
      <ComboboxInput placeholder="Ohne Firma – suchen oder neu anlegen…" />
      <ComboboxClear aria-label="Firma entfernen">×</ComboboxClear>
      <ComboboxTrigger aria-label="Firma: alle zeigen"><ChevronDownIcon aria-hidden="true" /></ComboboxTrigger>
    </div>
    <ComboboxContent>
      <ComboboxEmpty>Keine Firma gefunden.</ComboboxEmpty>
      <ComboboxList>
        {#each items as c (c.value)}<ComboboxItem value={c.value} label={c.label}>{c.label}</ComboboxItem>{/each}
        <ComboboxCreate minLength={1} onCreate={(name: string) => oncreate(name.trim())}>
          {#snippet children(state)}
            <PlusIcon aria-hidden="true" /> Firma „{state.query}“ anlegen
          {/snippet}
        </ComboboxCreate>
      </ComboboxList>
    </ComboboxContent>
  </Combobox>
  {#if error}<FieldError match>{error}</FieldError>{/if}
</Field>

<style>
  .picker-row {
    display: flex;
    align-items: center;
    gap: 0.25rem;
  }
  .picker-row :global([data-slot="combobox-input"]) {
    flex: 1;
  }
</style>
