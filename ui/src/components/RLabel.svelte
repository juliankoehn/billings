<script lang="ts">
  interface Props {
    number: string | null
    overdue?: boolean
    cancelled?: boolean
    size?: "sm" | "lg"
  }

  const { number, overdue = false, cancelled = false, size = "sm" }: Props = $props()
</script>

<span
  class="rlabel"
  data-size={size}
  data-draft={number ? undefined : ""}
  data-overdue={overdue ? "" : undefined}
  data-cancelled={cancelled ? "" : undefined}
>
  <span class="r" aria-hidden="true">R</span>
  <span class="no">{number ?? "Entwurf"}</span>
</span>

<style>
  .rlabel {
    display: inline-flex;
    align-items: stretch;
    border: 1.5px solid var(--ink);
    background: var(--paper);
    font-family: "Barlow Semi Condensed", "Barlow", sans-serif;
    font-weight: 600;
    letter-spacing: 0.04em;
    line-height: 1;
    white-space: nowrap;
    vertical-align: middle;
  }
  .r {
    display: grid;
    place-items: center;
    background: var(--ink);
    color: #fff;
    padding: 0.28rem 0.42rem;
    font-weight: 700;
  }
  .no {
    padding: 0.28rem 0.55rem;
    font-variant-numeric: tabular-nums;
  }
  [data-size="lg"] {
    font-size: 1.6rem;
    border-width: 2px;
  }
  [data-size="lg"] .r {
    padding: 0.3rem 0.55rem;
  }
  [data-size="lg"] .no {
    padding: 0.3rem 0.75rem;
  }
  [data-draft] {
    border-style: dashed;
    color: var(--quiet);
    border-color: var(--quiet);
  }
  [data-draft] .r {
    background: transparent;
    color: var(--quiet);
    border-inline-end: 1.5px dashed var(--quiet);
  }
  [data-overdue] {
    border-color: var(--alert);
    color: var(--alert);
  }
  [data-overdue] .r {
    background: var(--alert);
  }
  [data-cancelled] .no {
    text-decoration: line-through;
    color: var(--quiet);
  }
</style>
