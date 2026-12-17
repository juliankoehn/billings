<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import {
    Dialog,
    DialogBackdrop,
    DialogClose,
    DialogContent,
    DialogDescription,
    DialogTitle,
    DialogTrigger,
  } from "@ui-sdk/svelte/dialog"
  import { toApiError, useApi } from "../lib/api/client"
  import { draftInputOf } from "../lib/documents"
  import { useRouter } from "../lib/router.svelte"
  import { toast } from "../lib/toast"
  import NoRecipients from "./recipient/NoRecipients.svelte"
  import RecipientPicker from "./recipient/RecipientPicker.svelte"

  const api = useApi()
  const router = useRouter()
  let open = $state(false)
  let count = $state<number | null>(null)
  let customerId = $state<string | null>(null)
  let attentionId = $state<string | null>(null)

  function onOpenChange(next: boolean) {
    open = next
    if (next) {
      count = null
      customerId = null
      attentionId = null
    }
  }

  async function create() {
    if (!customerId) return
    try {
      let draft = await api.invoicesCreateDraft(customerId)
      if (attentionId) draft = await api.invoicesUpdateDraft(draft.id, { ...draftInputOf(draft), attentionId })
      open = false
      router.navigate(`#/invoices/${draft.id}`)
    } catch (e) {
      toast(toApiError(e).message)
    }
  }
</script>

<Dialog {open} {onOpenChange}>
  <DialogTrigger class="new-invoice">Neue Rechnung</DialogTrigger>
  <DialogBackdrop />
  <DialogContent>
    <DialogTitle>Neue Rechnung</DialogTitle>
    {#if open}
      {#if count === 0}
        <NoRecipients onnavigate={() => (open = false)} />
      {:else}
        <DialogDescription>An wen geht die Rechnung? Das Datum ist heute, der Leistungszeitraum der Vormonat.</DialogDescription>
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
          <Button data-variant="solid" disabled={!customerId} onclick={create}>Entwurf anlegen</Button>
        </div>
      {/if}
    {/if}
  </DialogContent>
</Dialog>
