<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { DateInput } from "@ui-sdk/svelte/date-input"
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog"
  import { Field, FieldLabel } from "@ui-sdk/svelte/field"
  import { todayIso } from "../../lib/format"
  import TextField from "../TextField.svelte"
  import PlaceholderMenu from "../custom/PlaceholderMenu.svelte"

  interface Props {
    open: boolean
    introDefault: string
    busy: boolean
    onconfirm: (input: { date: string; introText: string; closingText: string }) => void
  }

  let { open = $bindable(), introDefault, busy, onconfirm }: Props = $props()
  let date = $state<string | null>(todayIso())
  let introText = $state("")
  let closingText = $state("")

  $effect(() => {
    if (!open) return
    date = todayIso()
    introText = introDefault
    closingText = ""
  })
</script>

<Dialog bind:open>
  <DialogBackdrop />
  <DialogContent class="form-dialog">
    <DialogTitle>Auftragsbestätigung erstellen</DialogTitle>
    <DialogDescription>Bekommt eine eigene Nummer und wird als PDF eingefroren. {"{Nummer}"} und {"{Datum}"} stehen für Nummer und Datum des Angebots.</DialogDescription>
    <div class="dialog-form">
      <Field>
        <FieldLabel>Datum</FieldLabel>
        <DateInput locale="de-DE" bind:value={date} />
      </Field>
      <PlaceholderMenu scope="offer" bind:value={introText} label="Einleitungstext" class="wide">
        <TextField label="Einleitungstext" bind:value={introText} multiline />
      </PlaceholderMenu>
      <PlaceholderMenu scope="offer" bind:value={closingText} label="Schlusstext" class="wide">
        <TextField label="Schlusstext" bind:value={closingText} multiline />
      </PlaceholderMenu>
      <div class="dialog-actions wide">
        <DialogClose type="button">Abbrechen</DialogClose>
        <Button type="button" data-variant="solid" disabled={busy || !date} onclick={() => date && onconfirm({ date, introText, closingText })}>Auftragsbestätigung erstellen</Button>
      </div>
    </div>
  </DialogContent>
</Dialog>
