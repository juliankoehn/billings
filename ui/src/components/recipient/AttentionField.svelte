<script lang="ts">
  import { Field, FieldError, FieldLabel } from "@ui-sdk/svelte/field"
  import { Select, SelectContent, SelectItem, SelectSeparator, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { untrack } from "svelte"
  import { useApi } from "../../lib/api/client"
  import type { Customer } from "../../lib/api/generated/Customer"
  import { nameOf } from "../../lib/people"
  import PersonDialog from "../PersonDialog.svelte"

  interface Props {
    recipientId: string | null
    attentionId: string | null
    disabled?: boolean
    error?: string
  }

  let { recipientId, attentionId = $bindable(), disabled = false, error }: Props = $props()
  const api = useApi()
  const NONE = "none"
  const NEW = "new"

  let company = $state<string | null>(null)
  let contacts = $state<Customer[]>([])
  let dialogOpen = $state(false)

  async function load(recipient: string, keep: string | null) {
    const r = await api.customersGet(recipient)
    if (r.kind !== "company") return { company: null, contacts: [] }
    const list = await api.customersContactsOf(recipient)
    // Ein inzwischen gelöster oder gelöschter Ansprechpartner bleibt auf dem Dokument sichtbar.
    if (keep && !list.some((c) => c.id === keep)) list.push(await api.customersGet(keep))
    return { company: r.id, contacts: list }
  }

  $effect(() => {
    const recipient = recipientId
    const keep = attentionId
    if (!recipient) return
    if (untrack(() => company === recipient && (!keep || contacts.some((c) => c.id === keep)))) return
    void load(recipient, keep).then((r) => {
      if (recipientId !== recipient) return
      company = r.company
      contacts = r.contacts
    })
  })

  const items = $derived([
    { value: NONE, label: "Kein Ansprechpartner" },
    ...contacts.map((c) => ({ value: c.id, label: nameOf(c) })),
    ...(disabled ? [] : [{ value: NEW, label: "Neuer Kontakt…" }]),
  ])

  function pick(value: unknown, details: { cancel: () => void }) {
    if (value === NEW) {
      details.cancel()
      dialogOpen = true
      return
    }
    attentionId = !value || value === NONE ? null : (value as string)
  }

  async function created(person: Customer) {
    if (person.companyId !== company || !company) return
    contacts = await api.customersContactsOf(company)
    attentionId = person.id
  }
</script>

{#if company && company === recipientId}
  <Field invalid={error ? true : undefined}>
    <FieldLabel>Ansprechpartner</FieldLabel>
    <Select value={attentionId ?? NONE} onValueChange={pick} {disabled} {items}>
      <SelectTrigger><SelectValue /></SelectTrigger>
      <SelectContent>
        {#each items as i (i.value)}
          {#if i.value === NEW}<SelectSeparator />{/if}
          <SelectItem value={i.value}>{i.label}</SelectItem>
        {/each}
      </SelectContent>
    </Select>
    {#if error}<FieldError match>{error}</FieldError>{/if}
  </Field>
  <PersonDialog bind:open={dialogOpen} id={null} companyId={company} onsaved={created} container={document.body} />
{/if}
