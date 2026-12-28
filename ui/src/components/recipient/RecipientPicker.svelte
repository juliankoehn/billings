<script lang="ts">
  import { ChevronDownIcon } from "@lucide/svelte"
  import {
    Combobox,
    ComboboxContent,
    ComboboxEmpty,
    ComboboxInput,
    ComboboxItem,
    ComboboxLabel,
    ComboboxList,
    ComboboxTrigger,
  } from "@ui-sdk/svelte/combobox"
  import { Field, FieldDescription, FieldError } from "@ui-sdk/svelte/field"
  import { onMount, tick } from "svelte"
  import { useApi } from "../../lib/api/client"
  import type { Customer } from "../../lib/api/generated/Customer"
  import { companyIdsOf, nameOf } from "../../lib/people"

  interface Props {
    customerId: string | null
    /** Ansprechpartner; ohne Bindung (Projekte) wählt eine Person mit Firma nur die Firma. */
    attentionId?: string | null
    withAttention?: boolean
    /** Gewählten Ansprechpartner unter dem Feld nennen (Dialoge ohne eigenes Ansprechpartner-Feld). */
    showAttention?: boolean
    disabled?: boolean
    error?: string
    label?: string
    class?: string
    /** Nach dem Laden: alle möglichen Empfänger. */
    onloaded?: (recipients: Customer[]) => void
  }

  let {
    customerId = $bindable(),
    attentionId = $bindable(null),
    withAttention = true,
    showAttention = false,
    disabled = false,
    error,
    label = "Empfänger",
    class: className,
    onloaded,
  }: Props = $props()
  const api = useApi()

  type Entry = { value: string; label: string; recipient: string; attention: string | null; name: string }
  let entries = $state<Entry[]>([])
  let query = $state("")

  const recipientLabel = (id: string | null) => entries.find((e) => e.value === id && e.attention === null)?.label ?? ""

  onMount(async () => {
    const [billable, people] = await Promise.all([
      api.customersListFiltered({ billableOnly: true }),
      api.customersListFiltered({ kind: "person", billableOnly: false }),
    ])
    const companies = new Map(billable.filter((c) => c.kind === "company").map((c) => [c.id, c]))
    const own = (c: Customer): Entry => ({ value: c.id, label: nameOf(c), recipient: c.id, attention: null, name: nameOf(c) })
    const list = billable.map(own)
    if (customerId && !list.some((e) => e.value === customerId)) list.push(own(await api.customersGet(customerId)))
    for (const p of people) {
      for (const companyId of companyIdsOf(p)) {
        const company = companies.get(companyId)
        if (company) list.push({ value: `${p.id}:${companyId}`, label: `${nameOf(p)} – ${nameOf(company)}`, recipient: company.id, attention: p.id, name: nameOf(p) })
      }
    }
    entries = list.sort((a, b) => a.label.localeCompare(b.label, "de"))
    onloaded?.(billable)
  })

  const attentionName = $derived(attentionId ? entries.find((e) => e.attention === attentionId)?.name : undefined)

  $effect(() => {
    query = recipientLabel(customerId)
  })

  async function choose(value: unknown) {
    const entry = entries.find((e) => e.value === value)
    if (!entry) return
    if (entry.recipient !== customerId) {
      customerId = entry.recipient
      attentionId = withAttention ? entry.attention : null
    } else if (withAttention && entry.attention) {
      attentionId = entry.attention
    }
    await tick()
    query = recipientLabel(customerId)
  }
</script>

<Field invalid={error ? true : undefined} class={className}>
  <Combobox
    value={customerId}
    onValueChange={choose}
    bind:query
    items={entries}
    autoHighlight
    {disabled}
    onOpenChange={(open) => {
      if (!open) void tick().then(() => (query = recipientLabel(customerId)))
    }}
  >
    <ComboboxLabel>{label}</ComboboxLabel>
    <div class="picker-row">
      <ComboboxInput placeholder="Firma oder Kontakt suchen…" />
      <ComboboxTrigger aria-label={`${label}: alle zeigen`}><ChevronDownIcon aria-hidden="true" /></ComboboxTrigger>
    </div>
    <ComboboxContent>
      <ComboboxEmpty>Nichts gefunden.</ComboboxEmpty>
      <ComboboxList>
        {#each entries as e (e.value)}<ComboboxItem value={e.value} label={e.label}>{e.label}</ComboboxItem>{/each}
      </ComboboxList>
    </ComboboxContent>
  </Combobox>
  {#if showAttention && attentionName}<FieldDescription>z. Hd. {attentionName}</FieldDescription>{/if}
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
    min-width: 0;
  }
</style>
