<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { DateInput } from "@ui-sdk/svelte/date-input"
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog"
  import { Field, FieldDescription, FieldLabel } from "@ui-sdk/svelte/field"
  import { formatDate, todayIso } from "../lib/format"

  interface Props {
    open: boolean
    number: string | null
    invoiceDate: string
    onconfirm: (paidOn: string) => void | Promise<void>
  }

  let { open = $bindable(), number, invoiceDate, onconfirm }: Props = $props()
  let paidOn = $state<string | null>(todayIso())
  let busy = $state(false)

  const shift = (days: number) => {
    const d = new Date()
    d.setDate(d.getDate() - days)
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`
  }

  $effect(() => {
    if (open) paidOn = todayIso()
  })

  const invalid = $derived(!paidOn || paidOn > todayIso() || paidOn < invoiceDate)

  async function confirm() {
    if (!paidOn || invalid) return
    busy = true
    try {
      await onconfirm(paidOn)
      open = false
    } finally {
      busy = false
    }
  }
</script>

<Dialog bind:open>
  <DialogBackdrop />
  <DialogContent class="form-dialog">
    <DialogTitle>Zahlungseingang erfassen</DialogTitle>
    <DialogDescription>Rechnung {number} vom {formatDate(invoiceDate)}. Wann ist das Geld eingegangen?</DialogDescription>
    <div class="body">
      <Field invalid={paidOn && invalid ? true : undefined}>
        <FieldLabel>Zahlungsdatum</FieldLabel>
        <DateInput locale="de-DE" bind:value={paidOn} min={invoiceDate} max={todayIso()} />
        <FieldDescription>Zwischen Rechnungsdatum und heute.</FieldDescription>
      </Field>
      <div class="quick" role="group" aria-label="Schnellauswahl">
        <Button type="button" onclick={() => (paidOn = todayIso())}>Heute</Button>
        <Button type="button" onclick={() => (paidOn = shift(1))}>Gestern</Button>
        <Button type="button" onclick={() => (paidOn = shift(7))}>Vor einer Woche</Button>
      </div>
    </div>
    <div class="dialog-actions">
      <DialogClose type="button">Abbrechen</DialogClose>
      <Button type="button" data-variant="solid" disabled={invalid || busy} onclick={confirm}>Als bezahlt speichern</Button>
    </div>
  </DialogContent>
</Dialog>

<style>
  .body {
    display: flex;
    align-items: end;
    gap: 1rem;
    margin-top: 1.25rem;
    flex-wrap: wrap;
  }
  .quick {
    display: flex;
    gap: 0.4rem;
    padding-bottom: 1.6rem;
  }
</style>
