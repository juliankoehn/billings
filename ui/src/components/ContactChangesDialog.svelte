<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog"
  import { toApiError, useApi } from "../lib/api/client"
  import type { ContactChange } from "../lib/api/generated/ContactChange"
  import type { ContactField } from "../lib/api/generated/ContactField"
  import { fieldLabels } from "../lib/contacts"
  import { toast } from "../lib/toast"

  interface Props {
    open: boolean
    source: string
    changes: ContactChange[]
    /** Wird nach jeder erledigten Meldung aufgerufen, damit die Liste neu geprüft wird. */
    onresolved: () => void
    /** „Behalten“: Meldung für diesen Kunden bis zum nächsten Öffnen der Liste ausblenden. */
    ondismiss: (customerId: string) => void
  }

  let { open = $bindable(), source, changes, onresolved, ondismiss }: Props = $props()
  const api = useApi()
  // Standard: Adressbuch führt, also übernehmen.
  let skipped = $state<Record<string, boolean>>({})
  let error = $state("")

  const key = (customerId: string, field: ContactField) => `${customerId}:${field}`

  async function apply(change: ContactChange) {
    error = ""
    try {
      const decisions = change.fields.map((f) => ({ field: f.field, take: !skipped[key(change.customerId, f.field)] }))
      await api.contactsResolve(change.customerId, source, decisions)
      toast("Kontaktdaten abgeglichen")
      onresolved()
    } catch (e) {
      const err = toApiError(e)
      error = err.issues.length ? err.issues.map((i) => i.message).join(" · ") : err.message
    }
  }

  async function unlink(change: ContactChange) {
    try {
      await api.contactsUnlink(change.customerId)
      onresolved()
    } catch (e) {
      error = toApiError(e).message
    }
  }
</script>

<Dialog bind:open>
  <DialogBackdrop />
  <DialogContent class="form-dialog wide-dialog">
    <DialogTitle>Neue Kontaktdaten</DialogTitle>
    <DialogDescription>Das Adressbuch hat andere Angaben als Billings. Haken entfernen, um den Billings-Wert zu behalten.</DialogDescription>
    {#each changes as change (change.customerId)}
      <section class="change">
        <h3>{change.customerName}</h3>
        {#if change.status === "contactMissing"}
          <p>Der Kontakt wurde im Adressbuch nicht mehr gefunden.</p>
          <div class="dialog-actions">
            <Button type="button" onclick={() => ondismiss(change.customerId)}>Behalten</Button>
            <Button type="button" onclick={() => unlink(change)}>Verknüpfung lösen</Button>
          </div>
        {:else}
          {#each change.fields as f (f.field)}
            <label class="field-change">
              <input type="checkbox" checked={!skipped[key(change.customerId, f.field)]} onchange={(e) => (skipped[key(change.customerId, f.field)] = !e.currentTarget.checked)} />
              <span><strong>{fieldLabels[f.field]}</strong>: Billings „{f.billings || "—"}“ → Adressbuch „{f.contact || "—"}“</span>
            </label>
          {/each}
          <div class="dialog-actions">
            <Button type="button" data-variant="solid" onclick={() => apply(change)}>Anwenden</Button>
          </div>
        {/if}
      </section>
    {:else}
      <p class="muted">Nichts mehr zu prüfen.</p>
    {/each}
    {#if error}<p role="alert">{error}</p>{/if}
    <div class="dialog-actions"><DialogClose type="button">Schließen</DialogClose></div>
  </DialogContent>
</Dialog>

<style>
  .change {
    margin: 1rem 0;
  }
  .field-change {
    display: flex;
    gap: 0.5rem;
    align-items: baseline;
    margin: 0.25rem 0;
  }
</style>
