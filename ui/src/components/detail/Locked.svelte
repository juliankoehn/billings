<script lang="ts">
  import { LockIcon } from "@lucide/svelte"
  import { Tooltip, TooltipContent, TooltipTrigger } from "@ui-sdk/svelte/tooltip"
</script>

<Tooltip>
  <TooltipTrigger type="button" class="lock" aria-label="Aus dem Adressbuch"><LockIcon size={13} aria-hidden="true" /></TooltipTrigger>
  <TooltipContent class="lock-tip">Aus dem Adressbuch</TooltipContent>
</Tooltip>

<style>
  :global(.lock) {
    all: unset;
    display: inline-grid;
    place-items: center;
    color: var(--quiet);
    cursor: help;
    padding: 0.15rem;
  }
  :global(.lock:focus-visible) {
    outline: 2px solid var(--ink);
  }
</style>
