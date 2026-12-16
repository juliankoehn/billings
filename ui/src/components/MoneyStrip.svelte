<script lang="ts">
  import { formatMoney } from "../lib/format"

  export interface StripCell {
    label: string
    value: string
    money?: boolean
    hint: string
    alert?: boolean
  }

  interface Props {
    cells: StripCell[]
    label: string
  }

  const { cells, label }: Props = $props()
</script>

<section class="strip" aria-label={label} style={`--cols: ${cells.length}`}>
  {#each cells as cell, i (cell.label)}
    <div class="cell" role="group" aria-label={cell.label} data-lead={i === 0 ? "" : undefined} data-alert={cell.alert ? "" : undefined}>
      <div class="label-caps">{cell.label}</div>
      <div class="amount">{cell.money === false ? cell.value : formatMoney(cell.value)}</div>
      <div class="hint">{cell.hint}</div>
    </div>
  {/each}
</section>

<style>
  .strip {
    display: grid;
    grid-template-columns: 1.5fr repeat(calc(var(--cols) - 1), 1fr);
    background: var(--paper);
    border: var(--frame);
    margin-bottom: 2.25rem;
  }
  .cell {
    padding: 1.25rem 1.6rem 1.35rem;
    border-inline-end: 1px solid var(--rule);
    min-width: 0;
  }
  .cell:last-child {
    border-inline-end: 0;
  }
  .amount {
    font-family: "Barlow Semi Condensed", "Barlow", sans-serif;
    font-weight: 600;
    font-size: 2.25rem;
    line-height: 1.1;
    margin-top: 0.35rem;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  [data-lead] .amount {
    font-size: 3.25rem;
  }
  .hint {
    font-size: 0.85rem;
    color: var(--quiet);
    margin-top: 0.2rem;
  }
  [data-alert] .amount,
  [data-alert] .hint {
    color: var(--alert);
  }
  @media (max-width: 1000px) {
    .strip {
      grid-template-columns: 1fr 1fr;
    }
    .cell {
      border-bottom: 1px solid var(--rule);
    }
  }
</style>
