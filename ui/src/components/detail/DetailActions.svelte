<script lang="ts">
  import { EllipsisIcon } from "@lucide/svelte"
  import {
    AlertDialog,
    AlertDialogBackdrop,
    AlertDialogClose,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogTitle,
  } from "@ui-sdk/svelte/alert-dialog"
  import { Button } from "@ui-sdk/svelte/button"
  import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@ui-sdk/svelte/menu"
  import { toApiError, useApi } from "../../lib/api/client"
  import type { ContactSourceInfo } from "../../lib/api/generated/ContactSourceInfo"
  import type { Customer } from "../../lib/api/generated/Customer"
  import type { InvoiceSummary } from "../../lib/api/generated/InvoiceSummary"
  import type { LinkInfo } from "../../lib/api/generated/LinkInfo"
  import { nameOf } from "../../lib/people"
  import { useRouter } from "../../lib/router.svelte"
  import { toast } from "../../lib/toast"
  import InvoiceActions from "../recipient/InvoiceActions.svelte"

  interface Props {
    record: Customer
    /** Firma oder Kontakt ohne Firma: Rechnungen und Angebote. */
    billable: boolean
    invoices: InvoiceSummary[]
    link: LinkInfo | null
    /** Kontakte einer Firma, die beim Löschen eigenständig werden. */
    contactCount?: number
    source: ContactSourceInfo | null
    onedit: () => void
    ondeleted: () => void
  }

  const { record, billable, invoices, link, contactCount = 0, source, onedit, ondeleted }: Props = $props()
  const api = useApi()
  const router = useRouter()
  let confirmOpen = $state(false)

  async function newOffer() {
    try {
      const draft = await api.offersCreateDraft(record.id)
      router.navigate(`#/offers/${draft.id}`)
    } catch (e) {
      toast(toApiError(e).message)
    }
  }

  async function openInAddressBook() {
    if (!link) return
    try {
      await api.contactsOpen(link.source, link.externalId)
    } catch (e) {
      toast(toApiError(e).message)
    }
  }

  function action(value: unknown) {
    if (value === "edit") onedit()
    else if (value === "addressbook") void openInAddressBook()
    else if (value === "delete") confirmOpen = true
  }

  async function remove(value: unknown) {
    if (value !== "confirm") return
    try {
      await api.customersDelete(record.id)
    } catch (e) {
      toast(toApiError(e).message)
      return
    }
    toast(record.kind === "company" ? "Firma gelöscht" : "Kontakt gelöscht")
    ondeleted()
  }
</script>

<div class="detail-actions">
  {#if billable}
    <Button onclick={newOffer}>Neues Angebot</Button>
    <InvoiceActions recipientId={record.id} {invoices} />
  {/if}
  <Menu onAction={action}>
    <MenuTrigger class="icon-button" aria-label="Weitere Aktionen"><EllipsisIcon size={18} aria-hidden="true" /></MenuTrigger>
    <MenuContent>
      <MenuItem value="edit">Bearbeiten</MenuItem>
      {#if link && source?.canOpen}<MenuItem value="addressbook">Im Adressbuch öffnen</MenuItem>{/if}
      <MenuSeparator />
      <MenuItem value="delete">Löschen</MenuItem>
    </MenuContent>
  </Menu>
</div>

<AlertDialog bind:open={confirmOpen} container={document.body} onOpenChange={(o, details) => { if (!o) void remove(details.returnValue) }}>
  <AlertDialogBackdrop />
  <AlertDialogContent>
    <AlertDialogTitle>{nameOf(record)} löschen?</AlertDialogTitle>
    <AlertDialogDescription>
      {#if record.kind === "company" && contactCount}
        {contactCount === 1 ? "1 Kontakt wird" : `${contactCount} Kontakte werden`} von der Firma gelöst und bleiben erhalten.
      {:else}
        Der Eintrag verschwindet aus Listen und Auswahl; gestellte Rechnungen bleiben unverändert.
      {/if}
    </AlertDialogDescription>
    <div class="dialog-actions">
      <AlertDialogClose>Abbrechen</AlertDialogClose>
      <AlertDialogClose value="confirm" data-agent-confirm={`Löscht ${nameOf(record)}`}>Endgültig löschen</AlertDialogClose>
    </div>
  </AlertDialogContent>
</AlertDialog>

<style>
  .detail-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
  }
</style>
