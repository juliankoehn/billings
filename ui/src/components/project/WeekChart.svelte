<script lang="ts">
  import type { WeekMinutes } from "../../lib/api/generated/WeekMinutes"
  import { formatHours } from "../../lib/projects"

  interface Props {
    weeks: WeekMinutes[]
    color: string
  }

  const { weeks, color }: Props = $props()
  const width = 360
  const height = 96
  const gap = 6
  const max = $derived(Math.max(60, ...weeks.map((w) => w.minutes)))
  const bar = $derived((width - gap * (weeks.length - 1)) / Math.max(1, weeks.length))
  const total = $derived(weeks.reduce((s, w) => s + w.minutes, 0))

  function isoWeek(iso: string): number {
    const d = new Date(`${iso}T00:00:00Z`)
    d.setUTCDate(d.getUTCDate() + 3 - ((d.getUTCDay() + 6) % 7))
    const firstThursday = new Date(Date.UTC(d.getUTCFullYear(), 0, 4))
    return 1 + Math.round(((d.getTime() - firstThursday.getTime()) / 86400000 - 3 + ((firstThursday.getUTCDay() + 6) % 7)) / 7)
  }

  const label = $derived(
    `Stunden je Woche, letzte ${weeks.length} Wochen, insgesamt ${formatHours(total / 60)}: ` +
      weeks.filter((w) => w.minutes > 0).map((w) => `KW ${isoWeek(w.weekStart)} ${formatHours(w.minutes / 60)}`).join(", "),
  )
</script>

<figure class="chart">
  <svg viewBox={`0 0 ${width} ${height + 18}`} role="img" aria-label={label}>
    <line x1="0" x2={width} y1={height} y2={height} stroke="var(--rule)" />
    {#each weeks as w, i (w.weekStart)}
      {@const h = (w.minutes / max) * (height - 4)}
      <rect x={i * (bar + gap)} y={height - h} width={bar} height={h} fill={color}>
        <title>KW {isoWeek(w.weekStart)}: {formatHours(w.minutes / 60)}</title>
      </rect>
      {#if i % 2 === weeks.length % 2}
        <text x={i * (bar + gap) + bar / 2} y={height + 13} text-anchor="middle">KW {isoWeek(w.weekStart)}</text>
      {/if}
    {/each}
  </svg>
  <figcaption>Stunden je Woche · {formatHours(total / 60)} in {weeks.length} Wochen</figcaption>
</figure>

<style>
  .chart {
    margin: 0;
  }
  svg {
    width: 100%;
    max-width: 30rem;
    height: auto;
    display: block;
  }
  text {
    font-size: 9px;
    fill: var(--quiet);
  }
  figcaption {
    font-size: 0.8rem;
    color: var(--quiet);
    margin-top: 0.25rem;
  }
</style>
