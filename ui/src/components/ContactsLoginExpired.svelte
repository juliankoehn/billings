<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { toApiError, useApi } from "../lib/api/client"
  import type { Availability } from "../lib/api/generated/Availability"
  import type { ContactSourceInfo } from "../lib/api/generated/ContactSourceInfo"
  import { isIcloudSource } from "../lib/contacts"

  interface Props {
    source: ContactSourceInfo
    /** Neue Verfügbarkeit nach „Erneut versuchen“. */
    onretry: (availability: Availability) => void
    /** Klick auf den Einstellungs-Link (z. B. um einen Dialog zu schließen). */
    onnavigate?: () => void
  }

  const { source, onretry, onnavigate }: Props = $props()
  const api = useApi()
  let busy = $state(false)
  let error = $state("")

  const subject = $derived(isIcloudSource(source) ? "iCloud-Anmeldung" : "Anmeldung am CardDAV-Server")

  async function retry() {
    busy = true
    error = ""
    try {
      onretry(await api.contactsRequestAccess(source.id))
    } catch (e) {
      error = toApiError(e).message
    } finally {
      busy = false
    }
  }
</script>

<p class="expired" role="status">
  <span>{subject} abgelaufen – <a href="#/settings/integrations" onclick={() => onnavigate?.()}>in den Einstellungen erneuern</a></span>
  <Button type="button" onclick={retry} disabled={busy}>Erneut versuchen</Button>
</p>
{#if error}<p role="alert">{error}</p>{/if}

<style>
  .expired {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    align-items: center;
    margin: 0 0 1rem;
  }
</style>
