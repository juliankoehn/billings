<script lang="ts">
  import { Square } from "@lucide/svelte"
  import { formatClock, useTimer } from "../lib/timer.svelte"

  const timer = useTimer()
  const clock = $derived(formatClock(timer.elapsedSeconds))
</script>

{#if timer.running}
  <div class="badge">
    <a href={`#/projects/${timer.running.entry.projectId}`} aria-label={`Timer läuft: ${timer.running.projectName} ${clock}`}>
      <span class="dot" style:background={timer.running.projectColor} aria-hidden="true"></span>
      <span class="name">{timer.running.projectName}</span>
      <span class="clock">{clock}</span>
    </a>
    <button type="button" aria-label="Timer stoppen" onclick={() => void timer.stop()}>
      <Square size={14} aria-hidden="true" fill="currentColor" />
    </button>
  </div>
{/if}

<style>
  .badge {
    display: flex;
    align-items: stretch;
    border: var(--frame);
    background: var(--paper);
  }
  a {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    padding: 0.3rem 0.6rem;
    color: var(--ink);
    text-decoration: none;
    font-weight: 600;
  }
  .dot {
    width: 0.6rem;
    height: 0.6rem;
    animation: pulse 1.6s ease-in-out infinite;
  }
  .name {
    max-width: 12rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .clock {
    font-variant-numeric: tabular-nums;
  }
  button {
    display: grid;
    place-items: center;
    width: 2rem;
    border: none;
    border-left: var(--frame);
    background: var(--ink);
    color: var(--paper);
    cursor: pointer;
  }
  @keyframes pulse {
    50% {
      opacity: 0.35;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .dot {
      animation: none;
    }
  }
</style>
