<script lang="ts">
  import { Checkbox, CheckboxIndicator } from "@ui-sdk/svelte/checkbox"
  import type { PaymentMethod } from "../lib/api/generated/PaymentMethod"

  interface Props {
    methods: PaymentMethod[]
    selected: string[]
    legend: string
    disabled?: boolean
    onchange?: () => void
  }

  let { methods, selected = $bindable(), legend, disabled = false, onchange }: Props = $props()

  function toggle(id: string, on: boolean) {
    const next = on ? [...selected, id] : selected.filter((s) => s !== id)
    selected = methods.map((m) => m.id).filter((m) => next.includes(m))
    onchange?.()
  }

  const describe = (m: PaymentMethod) =>
    m.kind === "bank" ? `IBAN ${m.iban.replace(/\s/g, "").replace(/(.{4})/g, "$1 ").trim()}` : `paypal.me/${m.paypalMe}`
</script>

<fieldset class="choice" {disabled}>
  <legend>{legend}</legend>
  {#each methods as m (m.id)}
    <label>
      <Checkbox checked={selected.includes(m.id)} {disabled} onCheckedChange={(on) => toggle(m.id, on === true)}>
        <CheckboxIndicator />
      </Checkbox>
      <span class="name">{m.label}</span>
      <span class="muted detail">{describe(m)}{m.showQr ? (m.kind === "bank" ? " · GiroCode" : " · QR-Code") : ""}</span>
    </label>
  {:else}
    <p class="muted">Noch keine Zahlungswege angelegt (Einstellungen → Zahlung).</p>
  {/each}
</fieldset>

<style>
  .choice {
    border: 0;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }
  legend {
    font-weight: 500;
    margin-bottom: 0.45rem;
  }
  label {
    display: flex;
    align-items: center;
    gap: 0.55rem;
  }
  .name {
    font-weight: 600;
  }
  .detail {
    font-size: 0.85rem;
  }
  p {
    margin: 0;
  }
</style>
