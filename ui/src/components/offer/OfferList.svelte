<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { onMount } from "svelte"
  import { toApiError, useApi } from "../../lib/api/client"
  import type { OfferSummary } from "../../lib/api/generated/OfferSummary"
  import { useRouter } from "../../lib/router.svelte"
  import { toast } from "../../lib/toast"
  import OfferTable from "./OfferTable.svelte"

  interface Props {
    customerId: string
    projectId?: string | null
  }

  const { customerId, projectId = null }: Props = $props()
  const api = useApi()
  const router = useRouter()
  const id = $props.id()
  let offers = $state<OfferSummary[]>([])
  let loaded = $state(false)

  onMount(async () => {
    offers = await api.offersList(undefined, customerId, projectId ?? undefined)
    loaded = true
  })

  async function create() {
    try {
      const draft = await api.offersCreateDraft(customerId)
      if (projectId) {
        await api.offersUpdateDraft(draft.id, {
          customerId, projectId, offerDate: draft.offerDate, validUntil: draft.validUntil, title: draft.title,
          introText: draft.introText, closingText: draft.closingText, lines: [], paymentPlan: [],
        })
      }
      router.navigate(`#/offers/${draft.id}`)
    } catch (e) {
      toast(toApiError(e).message)
    }
  }
</script>

<section aria-labelledby={`${id}-title`} class="offers">
  <div class="head">
    <h2 id={`${id}-title`}>Angebote</h2>
    <Button onclick={create}>Neues Angebot</Button>
  </div>
  <OfferTable {offers} {loaded} hideCustomer label="Angebote des Empfängers" empty="Noch keine Angebote." />
</section>

<style>
  .offers {
    margin-bottom: 2rem;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 0.75rem;
  }
  h2 {
    font-size: 1.15rem;
    margin: 0;
  }
</style>
