<script lang="ts">
  import { ChevronDownIcon } from "@lucide/svelte"
  import { Collapsible, CollapsiblePanel, CollapsibleTrigger } from "@ui-sdk/svelte/collapsible"
  import { untrack, type Snippet } from "svelte"
  import { cardOpen, rememberCard } from "./cards"

  interface Props {
    /** Schlüssel für den gemerkten Zustand. */
    card: string
    title: string
    action?: Snippet
    children: Snippet
  }

  const { card, title, action, children }: Props = $props()
  const uid = $props.id()
  let open = $state(untrack(() => cardOpen(card)))
</script>

<section class="detail-card" aria-labelledby={`${uid}-title`}>
  <Collapsible bind:open onOpenChange={(o) => rememberCard(card, o)}>
    <div class="card-head">
      <h2 id={`${uid}-title`}>
        <CollapsibleTrigger class="card-trigger">
          <ChevronDownIcon size={16} aria-hidden="true" class="chevron" />{title}
        </CollapsibleTrigger>
      </h2>
      {#if action}<div class="card-action">{@render action()}</div>{/if}
    </div>
    <CollapsiblePanel class="card-body">{@render children()}</CollapsiblePanel>
  </Collapsible>
</section>

<style>
  .detail-card {
    border: var(--frame);
    background: var(--paper);
  }
  .card-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    padding: 0.35rem 0.5rem 0.35rem 0.4rem;
  }
  h2 {
    margin: 0;
    font-size: 0.95rem;
  }
  .card-head :global(.card-trigger) {
    all: unset;
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    cursor: pointer;
    font-weight: 700;
    padding: 0.25rem;
  }
  .card-head :global(.card-trigger:focus-visible) {
    outline: 2px solid var(--ink);
    outline-offset: 1px;
  }
  .card-head :global(.chevron) {
    transition: transform 150ms ease-out;
  }
  .card-head :global(.card-trigger:not([aria-expanded="true"]) .chevron) {
    transform: rotate(-90deg);
  }
  .detail-card :global(.card-body) {
    padding: 0 0.9rem 0.9rem;
  }
  .card-action {
    display: flex;
    gap: 0.25rem;
  }
</style>
