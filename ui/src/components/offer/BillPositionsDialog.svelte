<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog"
  import { Field, FieldError } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import type { Offer } from "../../lib/api/generated/Offer"
  import type { PositionQuantity } from "../../lib/api/generated/PositionQuantity"
  import type { createErrors } from "../../lib/errors.svelte"
  import { formatNumber, parseDecimalDe } from "../../lib/format"

  interface Props {
    open: boolean
    offer: Offer
    busy: boolean
    errors: ReturnType<typeof createErrors>
    onbill: (quantities: PositionQuantity[]) => void
  }

  let { open = $bindable(), offer, busy, errors, onbill }: Props = $props()
  let now = $state<Record<string, string>>({})
  let invalid = $state<string[]>([])

  $effect(() => {
    if (open) invalid = []
    if (open) now = Object.fromEntries(offer.billing.map((b) => [b.offerLineId, Number(b.open) > 0 ? formatNumber(b.open) : ""]))
  })

  const extra = (offered: string, billed: string, input: string) => {
    const q = Number(parseDecimalDe(input) ?? "0")
    const over = Number(billed) + q - Number(offered)
    return q > 0 && over > 0 ? over : 0
  }

  function submit() {
    invalid = offer.billing.filter((b) => (now[b.offerLineId] ?? "").trim() !== "" && parseDecimalDe(now[b.offerLineId]) === null).map((b) => b.offerLineId)
    if (invalid.length) return
    onbill(offer.billing.map((b) => ({ offerLineId: b.offerLineId, quantity: parseDecimalDe(now[b.offerLineId] ?? "") ?? "0" })))
  }
</script>

<Dialog bind:open>
  <DialogBackdrop />
  <DialogContent class="form-dialog wide-dialog">
    <DialogTitle>Positionen abrechnen</DialogTitle>
    <DialogDescription>Die Mengen landen in einem neuen Rechnungsentwurf. Vorbelegt ist, was noch offen ist.</DialogDescription>
    <table>
      <thead>
        <tr><th>Position</th><th class="num">Angeboten</th><th class="num">Abgerechnet</th><th class="num">Offen</th><th>Jetzt abrechnen</th></tr>
      </thead>
      <tbody>
        {#each offer.billing as b, i (b.offerLineId)}
          {@const over = extra(b.offered, b.billed, now[b.offerLineId] ?? "")}
          {@const message = invalid.includes(b.offerLineId) ? "Ungültige Menge" : errors.for(`quantities.${i}`)}
          <tr>
            <td>{b.title}</td>
            <td class="num">{formatNumber(b.offered)}</td>
            <td class="num">{formatNumber(b.billed)}</td>
            <td class="num">{formatNumber(b.open)}</td>
            <td>
              <Field invalid={message ? true : undefined}>
                <Input aria-label={`Jetzt abrechnen ${b.title}`} inputmode="decimal" bind:value={now[b.offerLineId]} class="narrow" />
                {#if over > 0}<span class="over" role="status">Mehrmenge +{formatNumber(String(over))}</span>{/if}
                <FieldError>{message}</FieldError>
              </Field>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if errors.for("quantities")}<p class="error" role="alert">{errors.for("quantities")}</p>{/if}
    <div class="dialog-actions">
      <DialogClose type="button">Abbrechen</DialogClose>
      <Button type="button" data-variant="solid" disabled={busy} onclick={submit}>Rechnungsentwurf erstellen</Button>
    </div>
  </DialogContent>
</Dialog>

<style>
  table {
    width: 100%;
    border-collapse: collapse;
    margin-bottom: 1rem;
  }
  th,
  td {
    text-align: left;
    padding: 0.4rem 0.5rem;
    border-bottom: 1px solid var(--rule-soft);
    vertical-align: top;
  }
  th {
    font-size: 0.78rem;
    font-weight: 600;
    color: var(--quiet);
  }
  .num {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .over,
  .error {
    display: block;
    color: var(--alert);
    font-size: 0.8rem;
    margin-top: 0.2rem;
  }
</style>
