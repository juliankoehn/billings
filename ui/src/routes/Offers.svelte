<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog"
  import { Field, FieldLabel } from "@ui-sdk/svelte/field"
  import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/svelte/segmented-control"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { onMount } from "svelte"
  import ColumnPicker from "../components/custom/ColumnPicker.svelte"
  import CustomFilters from "../components/custom/CustomFilters.svelte"
  import DocumentsSwitch from "../components/DocumentsSwitch.svelte"
  import OfferTable from "../components/offer/OfferTable.svelte"
  import { useApi } from "../lib/api/client"
  import type { Customer } from "../lib/api/generated/Customer"
  import type { OfferSummary } from "../lib/api/generated/OfferSummary"
  import { CustomList } from "../lib/customList.svelte"
  import { useRouter } from "../lib/router.svelte"

  const api = useApi()
  const router = useRouter()
  let offers = $state<OfferSummary[]>([])
  let loaded = $state(false)
  let filter = $state<string>("all")
  let dialogOpen = $state(false)
  let customers = $state<Customer[]>([])
  let customerId = $state<string | null>(null)
  const custom = new CustomList(api, "offers")

  onMount(async () => {
    void custom.load()
    offers = await api.offersList()
    loaded = true
  })

  const visible = $derived(
    filter === "all"
      ? offers
      : filter === "billed"
        ? offers.filter((o) => o.state === "billed" || o.state === "inBilling" || o.state === "partiallyBilled")
        : filter === "open"
          ? offers.filter((o) => o.state === "open" || o.state === "expired")
          : offers.filter((o) => o.state === filter),
  )

  async function openDialog() {
    customers = await api.customersList()
    customerId = customers.length === 1 ? customers[0].id : null
    dialogOpen = true
  }

  async function create() {
    if (!customerId) return
    const draft = await api.offersCreateDraft(customerId)
    dialogOpen = false
    router.navigate(`#/offers/${draft.id}`)
  }
</script>

<header class="page-header">
  <h1>Angebote</h1>
  <Button data-variant="solid" onclick={openDialog}>Neues Angebot</Button>
</header>

<div class="toolbar">
  <DocumentsSwitch current="offers" />
  <SegmentedControl aria-label="Angebote filtern" bind:value={filter as string | null}>
    <SegmentedControlIndicator />
    <SegmentedControlItem value="all">Alle</SegmentedControlItem>
    <SegmentedControlItem value="draft">Entwürfe</SegmentedControlItem>
    <SegmentedControlItem value="open">Offen</SegmentedControlItem>
    <SegmentedControlItem value="accepted">Angenommen</SegmentedControlItem>
    <SegmentedControlItem value="rejected">Abgelehnt</SegmentedControlItem>
    <SegmentedControlItem value="billed">Abgerechnet</SegmentedControlItem>
  </SegmentedControl>
</div>

{#if custom.active.length}
  <div class="list-tools"><ColumnPicker {custom} /><CustomFilters {custom} /></div>
{/if}

<OfferTable offers={visible} {loaded} {custom} label="Angebote" empty={filter === "all" ? "Noch keine Angebote. Lege mit „Neues Angebot“ das erste an." : "Keine Angebote in diesem Filter."} />

<Dialog bind:open={dialogOpen}>
  <DialogBackdrop />
  <DialogContent>
    <DialogTitle>Neues Angebot</DialogTitle>
    {#if customers.length}
      <DialogDescription>Für welchen Kunden? Datum heute, Gültigkeit aus den Einstellungen.</DialogDescription>
      <Field>
        <FieldLabel>Kunde</FieldLabel>
        <Select bind:value={customerId} placeholder="Kunde wählen" items={customers.map((c) => ({ value: c.id, label: c.companyName || c.contactName }))}>
          <SelectTrigger><SelectValue /></SelectTrigger>
          <SelectContent>
            {#each customers as c (c.id)}<SelectItem value={c.id}>{c.companyName || c.contactName}</SelectItem>{/each}
          </SelectContent>
        </Select>
      </Field>
      <div class="dialog-actions">
        <DialogClose>Abbrechen</DialogClose>
        <Button data-variant="solid" disabled={!customerId} onclick={create}>Angebot anlegen</Button>
      </div>
    {:else}
      <DialogDescription>Lege zuerst einen Kunden an.</DialogDescription>
      <div class="dialog-actions">
        <DialogClose>Schließen</DialogClose>
        <a class="button-link" href="#/customers/new" onclick={() => (dialogOpen = false)}>Neuer Kunde</a>
      </div>
    {/if}
  </DialogContent>
</Dialog>

<style>
  .toolbar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 0.75rem;
  }
</style>
