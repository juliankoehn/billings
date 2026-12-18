<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { toApiError, useApi } from "../../lib/api/client"
  import type { InvoiceSummary } from "../../lib/api/generated/InvoiceSummary"
  import { useRouter } from "../../lib/router.svelte"
  import { toast } from "../../lib/toast"

  interface Props {
    recipientId: string
    invoices: InvoiceSummary[]
  }

  const { recipientId, invoices }: Props = $props()
  const api = useApi()
  const router = useRouter()
  const lastInvoice = $derived(invoices.filter((i) => i.status !== "draft").sort((a, b) => b.invoiceDate.localeCompare(a.invoiceDate))[0])

  async function newInvoice() {
    try {
      const draft = await api.invoicesCreateDraft(recipientId)
      router.navigate(`#/invoices/${draft.id}`)
    } catch (e) {
      toast(toApiError(e).message)
    }
  }

  async function duplicateLast() {
    if (!lastInvoice) return
    const copy = await api.invoicesDuplicate(lastInvoice.id)
    toast("Duplikat angelegt", { description: "Leistungszeitraum um einen Monat weitergesetzt." })
    router.navigate(`#/invoices/${copy.id}`)
  }
</script>

{#if lastInvoice}<Button onclick={duplicateLast}>Letzte duplizieren</Button>{/if}
<Button data-variant="solid" onclick={newInvoice}>Neue Rechnung</Button>
