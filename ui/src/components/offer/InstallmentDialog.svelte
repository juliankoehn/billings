<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { DateInput } from "@ui-sdk/svelte/date-input"
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog"
  import { Field, FieldError, FieldLabel } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import { Radio, RadioGroup, RadioIndicator } from "@ui-sdk/svelte/radio"
  import type { InstallmentInput } from "../../lib/api/generated/InstallmentInput"
  import type { Offer } from "../../lib/api/generated/Offer"
  import type { Project } from "../../lib/api/generated/Project"
  import type { createErrors } from "../../lib/errors.svelte"
  import { formatMoney, formatNumber, parseDecimalDe, todayIso } from "../../lib/format"

  interface Props {
    open: boolean
    offer: Offer
    project: Project | null
    busy: boolean
    errors: ReturnType<typeof createErrors>
    oncreate: (input: InstallmentInput) => void
  }

  let { open = $bindable(), offer, project, busy, errors, oncreate }: Props = $props()
  const uid = $props.id()

  let choice = $state("free")
  let mode = $state<"percent" | "net">("percent")
  let value = $state("")
  let from = $state<string | null>(null)
  let to = $state<string | null>(null)

  function monthBounds(): [string, string] {
    const today = todayIso()
    const [y, m] = today.split("-").map(Number)
    const last = new Date(Date.UTC(y, m, 0)).getUTCDate()
    return [`${today.slice(0, 7)}-01`, `${today.slice(0, 7)}-${String(last).padStart(2, "0")}`]
  }

  function pick(c: string) {
    choice = c
    const item = c === "free" ? null : offer.paymentPlan[Number(c)]
    if (item) {
      mode = "percent"
      value = formatNumber(item.percent)
    }
  }

  $effect(() => {
    if (!open) return
    errors.clear()
    pick(offer.paymentPlan.length ? "0" : "free")
    if (!offer.paymentPlan.length) value = ""
    const [start, end] = monthBounds()
    from = project?.startDate ?? start
    to = project?.endDate ?? end
  })

  const parsed = $derived(parseDecimalDe(value))
  const net = $derived(
    parsed === null ? null : mode === "percent" ? Math.round(Number(offer.totals.netTotal) * Number(parsed)) / 100 : Number(parsed),
  )

  function submit() {
    if (parsed === null || !from || !to) return
    const item = choice === "free" ? null : offer.paymentPlan[Number(choice)]
    oncreate({
      label: item?.label ?? "Abschlag",
      percent: mode === "percent" ? parsed : null,
      net: mode === "net" ? parsed : null,
      serviceTime: from === to ? { type: "date", date: from } : { type: "period", from, to },
    })
  }
</script>

<Dialog bind:open>
  <DialogBackdrop />
  <DialogContent class="form-dialog">
    <DialogTitle>Abschlag erstellen</DialogTitle>
    <DialogDescription>
      Die Abschlagsrechnung wird je Steuersatz des Angebots aufgeteilt.{#if offer.remainingNet !== null}{" "}Noch nicht in Abschlägen: {formatMoney(offer.remainingNet)}.{/if}
    </DialogDescription>
    {#if offer.paymentPlan.length}
      <span id={`${uid}-plan`} class="group-label">Zahlungsplan</span>
      <RadioGroup aria-labelledby={`${uid}-plan`} value={choice} onValueChange={(v) => v && pick(v as string)} class="choices">
        {#each offer.paymentPlan as item, i (i)}
          <label class="choice"><Radio value={String(i)}><RadioIndicator /></Radio> {item.label} ({formatNumber(item.percent)} %)</label>
        {/each}
        <label class="choice"><Radio value="free"><RadioIndicator /></Radio> Frei</label>
      </RadioGroup>
    {/if}
    <span id={`${uid}-mode`} class="group-label">Höhe</span>
    <RadioGroup aria-labelledby={`${uid}-mode`} value={mode} onValueChange={(v) => v && (mode = v as "percent" | "net")} class="choices inline">
      <label class="choice"><Radio value="percent"><RadioIndicator /></Radio> Prozent</label>
      <label class="choice"><Radio value="net"><RadioIndicator /></Radio> Nettobetrag</label>
    </RadioGroup>
    <Field invalid={errors.for("percent") || errors.for("net") ? true : undefined}>
      <FieldLabel>{mode === "percent" ? "Prozent vom Angebotsnetto" : "Nettobetrag in €"}</FieldLabel>
      <div class="amount"><Input inputmode="decimal" bind:value /></div>
      <FieldError>{errors.for("percent") ?? errors.for("net")}</FieldError>
    </Field>
    <div class="dates">
      <Field>
        <FieldLabel>Leistung von</FieldLabel>
        <DateInput locale="de-DE" bind:value={from} />
      </Field>
      <Field>
        <FieldLabel>Leistung bis</FieldLabel>
        <DateInput locale="de-DE" bind:value={to} />
      </Field>
    </div>
    <p class="preview">{net === null ? "Betrag eingeben" : `Netto ${formatMoney(String(net))}`}</p>
    {#if errors.for("status")}<p class="error" role="alert">{errors.for("status")}</p>{/if}
    <div class="dialog-actions">
      <DialogClose type="button">Abbrechen</DialogClose>
      <Button type="button" data-variant="solid" disabled={busy || parsed === null || !from || !to} onclick={submit}>Abschlagsrechnung erstellen</Button>
    </div>
  </DialogContent>
</Dialog>

<style>
  .group-label {
    display: block;
    font-size: 0.85rem;
    font-weight: 600;
    margin: 0.75rem 0 0.35rem;
  }
  :global(.choices) {
    display: grid;
    gap: 0.4rem;
  }
  :global(.choices.inline) {
    display: flex;
    gap: 1.25rem;
  }
  .amount :global(input) {
    width: 10rem;
    text-align: right;
  }
  .choice {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    cursor: pointer;
  }
  .dates {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.75rem;
    margin-top: 0.75rem;
  }
  .preview {
    font-weight: 600;
    margin: 0.75rem 0 0;
  }
  .error {
    color: var(--alert);
  }
</style>
