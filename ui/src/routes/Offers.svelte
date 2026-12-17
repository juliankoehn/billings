<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog"
  import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/svelte/segmented-control"
  import { onMount } from "svelte"
  import ColumnPicker from "../components/custom/ColumnPicker.svelte"
  import CustomFilters from "../components/custom/CustomFilters.svelte"
  import DocumentsSwitch from "../components/DocumentsSwitch.svelte"
  import OfferTable from "../components/offer/OfferTable.svelte"
  import NoRecipients from "../components/recipient/NoRecipients.svelte"
  import RecipientPicker from "../components/recipient/RecipientPicker.svelte"
  import { toApiError, useApi } from "../lib/api/client"
  import { offerInputOf } from "../lib/documents"
  import { toast } from "../lib/toast"
  import type { OfferSummary } from "../lib/api/generated/OfferSummary"
  import { CustomList } from "../lib/customList.svelte"
  import { useRouter } from "../lib/router.svelte"

  const api = useApi()
  const router = useRouter()
  let offers = $state<OfferSummary[]>([])
  let loaded = $state(false)
  let filter = $state<string>("all")
  let dialogOpen = $state(false)
  let count = $state<number | null>(null)
  let customerId = $state<string | null>(null)
  let attentionId = $state<string | null>(null)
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

  function openDialog() {
    count = null
    customerId = null
    attentionId = null
    dialogOpen = true
  }

  async function create() {
    if (!customerId) return
    try {
      let draft = await api.offersCreateDraft(customerId)
      if (attentionId) draft = await api.offersUpdateDraft(draft.id, { ...offerInputOf(draft), attentionId })
      dialogOpen = false
      router.navigate(`#/offers/${draft.id}`)
    } catch (e) {
      toast(toApiError(e).message)
    }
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
    {#if dialogOpen}
      {#if count === 0}
        <NoRecipients onnavigate={() => (dialogOpen = false)} />
      {:else}
        <DialogDescription>An wen geht das Angebot? Datum heute, Gültigkeit aus den Einstellungen.</DialogDescription>
        <RecipientPicker
          bind:customerId
          bind:attentionId
          showAttention
          onloaded={(list) => {
            count = list.length
            if (list.length === 1) customerId = list[0].id
          }}
        />
        <div class="dialog-actions">
          <DialogClose>Abbrechen</DialogClose>
          <Button data-variant="solid" disabled={!customerId} onclick={create}>Angebot anlegen</Button>
        </div>
      {/if}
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
