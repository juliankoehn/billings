<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog"
  import { Field } from "@ui-sdk/svelte/field"
  import { Switch, SwitchThumb } from "@ui-sdk/svelte/switch"
  import type { PaymentKind } from "../lib/api/generated/PaymentKind"
  import type { PaymentMethod } from "../lib/api/generated/PaymentMethod"
  import IbanField from "./IbanField.svelte"
  import TextField from "./TextField.svelte"

  interface Props {
    open: boolean
    kind: PaymentKind
    method: PaymentMethod | null
    errors: (field: string) => string | undefined
    onsave: (method: PaymentMethod) => Promise<boolean>
  }

  let { open = $bindable(), kind, method, errors, onsave }: Props = $props()
  let draft = $state<PaymentMethod>(blank())
  let saving = $state(false)

  function blank(): PaymentMethod {
    return {
      id: crypto.randomUUID(),
      kind,
      label: kind === "paypal" ? "PayPal" : "",
      accountHolder: "",
      iban: "",
      bic: "",
      bankName: "",
      paypalMe: "",
      showQr: true,
      defaultOn: true,
    }
  }

  $effect(() => {
    if (open) draft = method ? { ...method } : blank()
  })

  const title = $derived(
    method ? (kind === "bank" ? "Bankkonto bearbeiten" : "PayPal bearbeiten") : kind === "bank" ? "Bankkonto hinzufügen" : "PayPal hinzufügen",
  )

  async function submit(event: SubmitEvent) {
    event.preventDefault()
    saving = true
    try {
      const method = $state.snapshot(draft)
      if (method.kind === "bank") method.iban = method.iban.replace(/[\s-]/g, "").toUpperCase()
      if (await onsave(method)) open = false
    } finally {
      saving = false
    }
  }
</script>

<Dialog bind:open container={document.body}>
  <DialogBackdrop />
  <DialogContent class="form-dialog">
    <DialogTitle>{title}</DialogTitle>
    <DialogDescription>
      {kind === "bank"
        ? "Mit GiroCode füllt die Banking-App Betrag, IBAN und Verwendungszweck automatisch aus."
        : "Der QR-Code öffnet paypal.me mit dem Rechnungsbetrag."}
    </DialogDescription>
    <form onsubmit={submit} class="dialog-form">
      <TextField label="Bezeichnung" bind:value={draft.label} error={errors("label")} placeholder={kind === "bank" ? "z. B. Hauptkonto" : "PayPal"} class="wide" />
      {#if kind === "bank"}
        <TextField label="Kontoinhaber" bind:value={draft.accountHolder} error={errors("accountHolder")} class="wide" />
        <IbanField bind:value={draft.iban} error={errors("iban")} class="wide" />
        <TextField label="BIC" bind:value={draft.bic} />
        <TextField label="Bank" bind:value={draft.bankName} />
      {:else}
        <TextField label="PayPal.me-Name" bind:value={draft.paypalMe} error={errors("paypalMe")} description="Der Teil nach paypal.me/" class="wide" />
      {/if}
      <Field class="wide">
        <label class="switch-row"><Switch bind:checked={draft.showQr}><SwitchThumb /></Switch>{kind === "bank" ? "GiroCode auf der Rechnung" : "QR-Code auf der Rechnung"}</label>
      </Field>
      <Field class="wide">
        <label class="switch-row"><Switch bind:checked={draft.defaultOn}><SwitchThumb /></Switch>Standardmäßig auf neuen Rechnungen</label>
      </Field>
      <div class="dialog-actions wide">
        <DialogClose type="button">Abbrechen</DialogClose>
        <Button type="submit" data-variant="solid" disabled={saving}>Speichern</Button>
      </div>
    </form>
  </DialogContent>
</Dialog>

<style>
  .switch-row {
    display: flex;
    align-items: center;
    gap: 0.6rem;
  }
</style>
