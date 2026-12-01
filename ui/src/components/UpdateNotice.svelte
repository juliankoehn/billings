<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { Progress, ProgressIndicator, ProgressLabel, ProgressTrack, ProgressValue } from "@ui-sdk/svelte/progress"
  import type { UpdateState } from "../lib/update.svelte"

  interface Props {
    state: UpdateState
    onRestart: () => void
  }

  const { state, onRestart }: Props = $props()
  const phase = $derived(state.phase)
  const percent = $derived(
    phase.kind === "downloading" && phase.total ? Math.min(100, Math.round((phase.received / phase.total) * 100)) : null,
  )
</script>

<div class="slot" role="status">
  {#if phase.kind === "downloading"}
    <div class="notice" data-update="downloading">
      {#if percent === null}
        <Progress>
          <ProgressLabel>Update auf Version {phase.version} wird geladen</ProgressLabel>
          <ProgressTrack><ProgressIndicator /></ProgressTrack>
        </Progress>
      {:else}
        <Progress value={percent}>
          <ProgressLabel>Update auf Version {phase.version} wird geladen</ProgressLabel>
          <ProgressValue />
          <ProgressTrack><ProgressIndicator /></ProgressTrack>
        </Progress>
      {/if}
      <p class="hint">Du kannst normal weiterarbeiten.</p>
    </div>
  {:else if phase.kind === "installing"}
    <div class="notice" data-update="installing">
      <p class="title">Update {phase.version} wird installiert</p>
      <p class="hint">Bitte Billings jetzt nicht schließen.</p>
    </div>
  {:else if phase.kind === "ready"}
    <div class="notice" data-update="ready">
      <p class="title">Update {phase.version} installiert</p>
      <p class="hint">Wird beim nächsten Start aktiv.</p>
      <div class="actions">
        <Button type="button" data-variant="solid" onclick={onRestart}>Jetzt neu starten</Button>
        <Button type="button" onclick={() => state.dismiss()}>Später</Button>
      </div>
    </div>
  {:else if phase.kind === "failed"}
    <div class="notice" data-update="failed">
      <p class="title">Update {phase.version} fehlgeschlagen</p>
      <p class="hint">{phase.message}</p>
      <div class="actions">
        <Button type="button" onclick={() => state.dismiss()}>Schließen</Button>
      </div>
    </div>
  {/if}
</div>

<style>
  .slot {
    position: fixed;
    left: 1.25rem;
    bottom: 1.25rem;
    z-index: 50;
  }
  .notice {
    width: 20rem;
    padding: 0.9rem 1rem;
    background: var(--paper);
    border: var(--frame);
    box-shadow: 4px 4px 0 var(--band);
  }
  .notice :global([data-slot="progress"]) {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0.5rem;
    font-weight: 600;
  }
  .notice :global([data-slot="progress-track"]) {
    grid-column: 1 / -1;
  }
  .title {
    margin: 0;
    font-weight: 600;
  }
  .hint {
    margin: 0.35rem 0 0;
    color: var(--quiet);
  }
  .actions {
    display: flex;
    gap: 0.5rem;
    margin-top: 0.75rem;
  }
</style>
