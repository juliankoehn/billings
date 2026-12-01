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
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog"
  import { toApiError, useApi } from "../lib/api/client"
  import { parseDecimalDe } from "../lib/format"
  import { toast } from "../lib/toast"
  import TextField from "./TextField.svelte"

  interface Props {
    rates: string[]
  }

  let { rates = $bindable() }: Props = $props()
  const api = useApi()
  let addOpen = $state(false)
  let value = $state("")
  let error = $state<string | undefined>()

  const label = (r: string) => `${r.replace(".", ",")} %`

  async function persist(next: string[]) {
    const current = await api.settingsGet()
    const saved = await api.settingsSave({ ...current, taxRates: $state.snapshot(next) })
    rates = saved.taxRates
  }

  async function add(event: SubmitEvent) {
    event.preventDefault()
    const rate = parseDecimalDe(value)
    if (rate === null || Number(rate) < 0 || Number(rate) >= 100) {
      error = "Bitte einen Satz zwischen 0 und 100 eingeben, z. B. 19 oder 7,5"
      return
    }
    if (rates.some((r) => Number(r) === Number(rate))) {
      error = "Diesen Steuersatz gibt es schon"
      return
    }
    try {
      await persist([...rates, rate])
      toast(`Steuersatz ${label(rate)} hinzugefügt`)
      addOpen = false
    } catch (e) {
      error = toApiError(e).message
    }
  }

  async function remove(rate: string, open: boolean, returnValue: unknown) {
    if (open || returnValue !== "confirm") return
    try {
      await persist(rates.filter((r) => r !== rate))
      toast(`Steuersatz ${label(rate)} entfernt`)
    } catch (e) {
      toast(toApiError(e).message)
    }
  }
</script>

<div class="rates">
  <div class="head">
    <span class="title">Steuersätze</span>
    <Button type="button" onclick={() => { value = ""; error = undefined; addOpen = true }}>Steuersatz hinzufügen</Button>
  </div>
  <ul aria-label="Steuersätze">
    {#each rates as rate (rate)}
      <li>
        <span class="rate">{label(rate)}</span>
        {#if rates.length > 1}
          <AlertDialog container={document.body} onOpenChange={(open, d) => remove(rate, open, d.returnValue)}>
            <AlertDialogTrigger class="quiet-button" aria-label={`Steuersatz ${label(rate)} entfernen`}>Entfernen</AlertDialogTrigger>
            <AlertDialogBackdrop />
            <AlertDialogContent>
              <AlertDialogTitle>Steuersatz {label(rate)} entfernen?</AlertDialogTitle>
              <AlertDialogDescription>Bestehende Rechnungen behalten ihre Sätze. Produkte und Entwürfe mit diesem Satz musst du danach anpassen.</AlertDialogDescription>
              <div class="dialog-actions">
                <AlertDialogClose>Abbrechen</AlertDialogClose>
                <AlertDialogClose value="confirm" data-variant="solid" data-agent-confirm="Entfernt den Steuersatz">Entfernen</AlertDialogClose>
              </div>
            </AlertDialogContent>
          </AlertDialog>
        {/if}
      </li>
    {/each}
  </ul>
  <p class="muted hint">Änderungen hier gelten sofort.</p>
</div>

<Dialog bind:open={addOpen} container={document.body}>
  <DialogBackdrop />
  <DialogContent class="form-dialog">
    <DialogTitle>Steuersatz hinzufügen</DialogTitle>
    <DialogDescription>Der Satz steht danach in Produkten und Rechnungspositionen zur Auswahl.</DialogDescription>
    <form onsubmit={add} class="dialog-form">
      <TextField label="Satz in %" bind:value inputmode="decimal" placeholder="z. B. 7,5" {error} />
      <div class="dialog-actions wide">
        <DialogClose type="button">Abbrechen</DialogClose>
        <Button type="submit" data-variant="solid">Hinzufügen</Button>
      </div>
    </form>
  </DialogContent>
</Dialog>

<style>
  .rates {
    border: var(--frame);
    background: var(--paper);
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0.6rem 0.6rem 0.6rem 1rem;
    border-bottom: 1px solid var(--rule);
  }
  .title {
    font-weight: 600;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0.35rem 0.6rem 0.35rem 1rem;
    border-bottom: 1px solid var(--rule-soft);
    min-height: 2.5rem;
  }
  .rate {
    font-family: "Barlow Semi Condensed", "Barlow", sans-serif;
    font-weight: 600;
    font-size: 1.05rem;
  }
  .hint {
    margin: 0;
    padding: 0.5rem 1rem;
    font-size: 0.85rem;
  }
</style>
