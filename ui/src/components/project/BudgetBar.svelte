<script lang="ts">
  import { Meter, MeterLabel, MeterTrack } from "@ui-sdk/svelte/meter"
  import { formatMoney } from "../../lib/format"
  import { budgetLevel, formatHours } from "../../lib/projects"

  interface Segment {
    value: number
    tone: "solid" | "soft" | "hatched"
    label: string
  }

  interface Props {
    label: string
    unit: "eur" | "hours"
    max: number | null
    segments: Segment[]
    showLabel?: boolean
  }

  const { label, unit, max, segments, showLabel = false }: Props = $props()
  const total = $derived(segments.reduce((s, x) => s + x.value, 0))
  const level = $derived(budgetLevel(max ? total / max : null))
  const fmt = (v: number) => (unit === "eur" ? formatMoney(String(v)) : formatHours(v))
  const text = $derived(max ? `${fmt(total)} von ${fmt(max)}` : fmt(total))
  const width = (v: number) => `${max ? Math.min(100, (Math.max(0, v) / max) * 100) : 0}%`
</script>

<div class="budget" data-level={level}>
  {#if max}
    <Meter value={total} min={0} max={max} getValueLabel={() => text}>
      <MeterLabel class={showLabel ? "caption" : "sr-only"}>{label}</MeterLabel>
      <MeterTrack class="track">
        {#each segments as s (s.tone)}
          {#if s.value > 0}<span class="seg" data-tone={s.tone} style:width={width(s.value)} title={`${s.label}: ${fmt(s.value)}`}></span>{/if}
        {/each}
      </MeterTrack>
    </Meter>
  {/if}
  <span class="text">{text}</span>
</div>

<style>
  .budget {
    display: grid;
    gap: 0.3rem;
    min-width: 9rem;
  }
  .budget :global(.track) {
    display: flex;
    height: 0.5rem;
    background: var(--rule-soft);
    overflow: hidden;
  }
  .seg {
    display: block;
    height: 100%;
    background: var(--ink);
  }
  .seg[data-tone="soft"] {
    background: color-mix(in srgb, var(--ink) 45%, white);
  }
  .seg[data-tone="hatched"] {
    background: repeating-linear-gradient(135deg, var(--quiet) 0 3px, var(--rule) 3px 6px);
  }
  [data-level="warn"] .seg[data-tone="solid"] {
    background: #b45309;
  }
  [data-level="over"] .seg[data-tone="solid"] {
    background: var(--alert);
  }
  .text {
    font-size: 0.85rem;
    font-variant-numeric: tabular-nums;
  }
  [data-level="over"] .text {
    color: var(--alert);
    font-weight: 600;
  }
  .budget :global(.caption) {
    font-size: 0.72rem;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--quiet);
  }
</style>
