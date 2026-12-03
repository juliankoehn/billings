<script lang="ts">
  import { Trash2 } from "@lucide/svelte"
  import { Button } from "@ui-sdk/svelte/button"
  import { Field, FieldError } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import type { PaymentPlanItem } from "../../lib/api/generated/PaymentPlanItem"
  import type { createErrors } from "../../lib/errors.svelte"
  import { formatMoney, formatNumber, parseDecimalDe } from "../../lib/format"

  interface Props {
    plan: PaymentPlanItem[]
    netTotal: string
    readOnly: boolean
    errors: ReturnType<typeof createErrors>
  }

  let { plan = $bindable(), netTotal, readOnly, errors }: Props = $props()

  const sum = $derived(plan.reduce((s, p) => s + Number(parseDecimalDe(p.percent) ?? 0), 0))
  const amount = (percent: number) => formatMoney(String(Math.round(Number(netTotal) * percent) / 100))
</script>

<section class="plan" aria-labelledby="plan-title">
  <h2 id="plan-title">Zahlungsplan</h2>
  {#if plan.length}
    <ul>
      {#each plan as item, i (i)}
        <li>
          <Field invalid={errors.for(`paymentPlan.${i}.label`) ? true : undefined}>
            <Input aria-label={`Bezeichnung Abschlag ${i + 1}`} bind:value={item.label} disabled={readOnly} placeholder="z. B. bei Auftrag" />
            <FieldError>{errors.for(`paymentPlan.${i}.label`)}</FieldError>
          </Field>
          <Field invalid={errors.for(`paymentPlan.${i}.percent`) ? true : undefined}>
            <div class="percent">
              <Input aria-label={`Prozent Abschlag ${i + 1}`} inputmode="decimal" bind:value={item.percent} disabled={readOnly} class="narrow" />
              <span aria-hidden="true">%</span>
            </div>
            <FieldError>{errors.for(`paymentPlan.${i}.percent`)}</FieldError>
          </Field>
          <span class="num">{amount(Number(parseDecimalDe(item.percent) ?? 0))}</span>
          {#if !readOnly}
            <Button aria-label={`Abschlag ${i + 1} entfernen`} onclick={() => (plan = plan.filter((_, j) => j !== i))}>
              <Trash2 size={16} aria-hidden="true" />
            </Button>
          {/if}
        </li>
      {/each}
    </ul>
    <p class="sum" class:over={sum > 100}>Summe {formatNumber(String(sum))} % · {amount(sum)}</p>
    {#if errors.for("paymentPlan")}<p class="error" role="alert">{errors.for("paymentPlan")}</p>{/if}
  {:else}
    <p class="muted">Ohne Zahlungsplan lassen sich Abschläge frei anlegen.</p>
  {/if}
  {#if !readOnly}
    <Button onclick={() => (plan = [...plan, { label: "", percent: "" }])}>Abschlag hinzufügen</Button>
  {/if}
</section>

<style>
  .plan {
    margin: 1.25rem 0;
  }
  h2 {
    font-size: 1rem;
    margin: 0 0 0.5rem;
  }
  ul {
    list-style: none;
    margin: 0 0 0.5rem;
    padding: 0;
    display: grid;
    gap: 0.4rem;
  }
  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto 7rem auto;
    gap: 0.6rem;
    align-items: start;
  }
  .percent {
    display: flex;
    align-items: center;
    gap: 0.35rem;
  }
  .percent :global(input) {
    width: 5rem;
    text-align: right;
  }
  .num {
    text-align: right;
    font-variant-numeric: tabular-nums;
    padding-top: 0.45rem;
  }
  .sum {
    font-weight: 600;
    margin: 0 0 0.5rem;
  }
  .sum.over,
  .error {
    color: var(--alert);
  }
  .muted {
    color: var(--quiet);
    margin: 0 0 0.5rem;
  }
</style>
