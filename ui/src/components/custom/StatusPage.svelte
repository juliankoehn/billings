<script lang="ts">
  import { ChevronLeftIcon } from "@lucide/svelte"
  import type { CrmModel } from "../../lib/api/generated/CrmModel"
  import StatusOptionsEditor from "../crm/StatusOptionsEditor.svelte"
  import { modelLabel } from "./labels"
  import { claimPageFocus } from "./page-focus"

  interface Props {
    model: CrmModel
  }

  const { model }: Props = $props()
  let root = $state<HTMLElement>()

  $effect(() => {
    void claimPageFocus(root)
  })
</script>

<div class="dm-page" bind:this={root}>
  <a class="back" href={`#/settings/datamodel/${model}`}><ChevronLeftIcon aria-hidden="true" class="icon" />{modelLabel(model)}</a>
  <StatusOptionsEditor {model} />
</div>
