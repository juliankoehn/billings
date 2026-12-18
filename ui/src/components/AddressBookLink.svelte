<script lang="ts">
  import {
    AlertDialog,
    AlertDialogBackdrop,
    AlertDialogClose,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogTitle,
    AlertDialogTrigger,
  } from "@ui-sdk/svelte/alert-dialog"
  import { Button } from "@ui-sdk/svelte/button"
  import { toApiError, useApi } from "../lib/api/client"
  import type { ContactSourceInfo } from "../lib/api/generated/ContactSourceInfo"
  import type { LinkInfo } from "../lib/api/generated/LinkInfo"
  import { toast } from "../lib/toast"
  import ContactPickerDialog from "./ContactPickerDialog.svelte"

  interface Props {
    id: string
    link: LinkInfo | null
    source: ContactSourceInfo | null
    /** „Im Adressbuch bearbeiten“ zeigen (auf Detailseiten steht es im Menü ⋯). */
    openable?: boolean
    onchanged: () => void
  }

  const { id, link, source, openable = true, onchanged }: Props = $props()
  const api = useApi()
  let pickerOpen = $state(false)

  async function openInAddressBook() {
    if (!link) return
    try {
      await api.contactsOpen(link.source, link.externalId)
    } catch (e) {
      toast(toApiError(e).message)
    }
  }

  async function unlink(value: unknown) {
    if (value !== "confirm") return
    await api.contactsUnlink(id)
    toast("Verknüpfung gelöst")
    onchanged()
  }
</script>

{#if link}
  {#if openable && source?.canOpen}<Button onclick={openInAddressBook}>Im Adressbuch bearbeiten</Button>{/if}
  <AlertDialog container={document.body} onOpenChange={(open, details) => { if (!open) unlink(details.returnValue) }}>
    <AlertDialogTrigger class="quiet-button">Verknüpfung lösen</AlertDialogTrigger>
    <AlertDialogBackdrop />
    <AlertDialogContent>
      <AlertDialogTitle>Verknüpfung lösen?</AlertDialogTitle>
      <AlertDialogDescription>Die Felder sind danach wieder in Billings bearbeitbar.</AlertDialogDescription>
      <div class="dialog-actions">
        <AlertDialogClose>Abbrechen</AlertDialogClose>
        <AlertDialogClose value="confirm" data-agent-confirm="Löst die Verknüpfung mit dem Adressbuch">Lösen</AlertDialogClose>
      </div>
    </AlertDialogContent>
  </AlertDialog>
{:else if source}
  <Button onclick={() => (pickerOpen = true)}>Mit Adressbuch verknüpfen</Button>
{/if}
{#if source}<ContactPickerDialog bind:open={pickerOpen} {source} customerId={id} ondone={onchanged} />{/if}
