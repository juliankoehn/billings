<script lang="ts">
  import { Landmark, Wallet } from "@lucide/svelte"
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
  import { Switch, SwitchThumb } from "@ui-sdk/svelte/switch"
  import { toApiError, useApi } from "../lib/api/client"
  import type { PaymentKind } from "../lib/api/generated/PaymentKind"
  import type { PaymentMethod } from "../lib/api/generated/PaymentMethod"
  import { toast } from "../lib/toast"
  import PaymentMethodDialog from "./PaymentMethodDialog.svelte"

  interface Props {
    methods: PaymentMethod[]
  }

  let { methods = $bindable() }: Props = $props()
  const api = useApi()
  let dialogOpen = $state(false)
  let kind = $state<PaymentKind>("bank")
  let editing = $state<PaymentMethod | null>(null)
  let issues = $state<Record<string, string>>({})

  async function persist(next: PaymentMethod[]): Promise<boolean> {
    try {
      const current = await api.settingsGet()
      methods = (await api.settingsSave({ ...current, paymentMethods: $state.snapshot(next) })).paymentMethods
      issues = {}
      return true
    } catch (e) {
      const err = toApiError(e)
      issues = Object.fromEntries(err.issues.map((i) => [i.field.replace(/^paymentMethods\.\d+\./, ""), i.message]))
      if (!err.issues.length) toast(err.message)
      return false
    }
  }

  function open(k: PaymentKind, m: PaymentMethod | null) {
    kind = k
    editing = m
    issues = {}
    dialogOpen = true
  }

  async function save(m: PaymentMethod) {
    const exists = methods.some((x) => x.id === m.id)
    const ok = await persist(exists ? methods.map((x) => (x.id === m.id ? m : x)) : [...methods, m])
    if (ok) toast(exists ? "Zahlungsweg gespeichert" : "Zahlungsweg hinzugefügt")
    return ok
  }

  async function setDefault(m: PaymentMethod, on: boolean) {
    await persist(methods.map((x) => (x.id === m.id ? { ...x, defaultOn: on } : x)))
  }

  async function remove(m: PaymentMethod, isOpen: boolean, returnValue: unknown) {
    if (isOpen || returnValue !== "confirm") return
    if (await persist(methods.filter((x) => x.id !== m.id))) toast(`${m.label} entfernt`)
  }

  const fmtIban = (iban: string) => iban.replace(/\s/g, "").replace(/(.{4})/g, "$1 ").trim()
</script>

<div class="head">
  <p class="muted">Änderungen hier gelten sofort. Welche Wege auf einer Rechnung stehen, kannst du pro Firma, pro Kontakt und pro Rechnung übersteuern.</p>
  <div class="actions">
    <Button type="button" onclick={() => open("bank", null)}>Bankkonto hinzufügen</Button>
    <Button type="button" onclick={() => open("paypal", null)}>PayPal hinzufügen</Button>
  </div>
</div>

<ul class="methods" aria-label="Zahlungswege">
  {#each methods as m (m.id)}
    <li>
      <span class="icon" aria-hidden="true">
        {#if m.kind === "bank"}<Landmark size={20} />{:else}<Wallet size={20} />{/if}
      </span>
      <div class="info">
        <button type="button" class="link" onclick={() => open(m.kind, m)}>{m.label}</button>
        <div class="muted small">
          {m.kind === "bank" ? `${m.accountHolder} · ${fmtIban(m.iban)}${m.bankName ? ` · ${m.bankName}` : ""}` : `paypal.me/${m.paypalMe}`}
          {m.showQr ? (m.kind === "bank" ? " · GiroCode" : " · QR-Code") : ""}
        </div>
      </div>
      <label class="default">
        <Switch checked={m.defaultOn} onCheckedChange={(on) => setDefault(m, on)}><SwitchThumb /></Switch>
        Standard
      </label>
      <AlertDialog container={document.body} onOpenChange={(o, d) => remove(m, o, d.returnValue)}>
        <AlertDialogTrigger class="quiet-button" aria-label={`${m.label} entfernen`}>Entfernen</AlertDialogTrigger>
        <AlertDialogBackdrop />
        <AlertDialogContent>
          <AlertDialogTitle>„{m.label}“ entfernen?</AlertDialogTitle>
          <AlertDialogDescription>Gestellte Rechnungen behalten ihre Angaben. Bei Entwürfen, Firmen und Kontakten fällt dieser Weg weg.</AlertDialogDescription>
          <div class="dialog-actions">
            <AlertDialogClose>Abbrechen</AlertDialogClose>
            <AlertDialogClose value="confirm" data-variant="solid" data-agent-confirm="Entfernt den Zahlungsweg">Entfernen</AlertDialogClose>
          </div>
        </AlertDialogContent>
      </AlertDialog>
    </li>
  {:else}
    <li class="empty muted">Noch keine Zahlungswege. Ohne Zahlungsweg lässt sich keine Rechnung stellen.</li>
  {/each}
</ul>

<PaymentMethodDialog bind:open={dialogOpen} {kind} method={editing} errors={(f) => issues[f]} onsave={save} />

<style>
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
    margin: 1rem 0;
    max-width: 52rem;
  }
  .head p {
    margin: 0;
    max-width: 32rem;
  }
  .methods {
    list-style: none;
    margin: 0;
    padding: 0;
    border: var(--frame);
    background: var(--paper);
    max-width: 52rem;
  }
  li {
    display: flex;
    align-items: center;
    gap: 1rem;
    padding: 0.8rem 1rem;
    border-bottom: 1px solid var(--rule-soft);
  }
  li:last-child {
    border-bottom: 0;
  }
  .icon {
    display: grid;
    place-items: center;
    width: 2.25rem;
    height: 2.25rem;
    border: 1.5px solid var(--ink);
  }
  .info {
    flex: 1;
    min-width: 0;
  }
  .small {
    font-size: 0.85rem;
  }
  .default {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.9rem;
  }
  .empty {
    justify-content: center;
    padding-block: 2rem;
  }
</style>
