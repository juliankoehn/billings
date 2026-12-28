<script lang="ts">
  import { Tooltip, TooltipContent, TooltipTrigger } from "@ui-sdk/svelte/tooltip"
  import type { Component } from "svelte"

  interface Props {
    /** Name des Knopfs und Text des Tooltips. */
    label: string
    icon: Component<{ size?: number; "aria-hidden"?: "true" }>
    disabled?: boolean
    onclick: () => void
  }

  const { label, icon: Icon, disabled = false, onclick }: Props = $props()
</script>

<Tooltip>
  <TooltipTrigger type="button" class="icon-action" aria-label={label} {disabled} {onclick}><Icon size={18} aria-hidden="true" /></TooltipTrigger>
  <TooltipContent side="bottom">{label}</TooltipContent>
</Tooltip>

<style>
  :global(.icon-action) {
    aspect-ratio: 1;
    padding-inline: 0;
    justify-content: center;
  }
</style>
