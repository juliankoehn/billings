<script lang="ts">
  import type { CustomModel } from "../../lib/api/generated/CustomModel"
  import DataModelOverview from "./DataModelOverview.svelte"
  import FieldPage from "./FieldPage.svelte"
  import { MODELS } from "./labels"
  import ModelFields from "./ModelFields.svelte"
  import StatusPage from "./StatusPage.svelte"

  interface Props {
    /** Pfad unter `#/settings/datamodel`: Modell, dann `new`, `status` oder eine Feld-ID. */
    path: string[]
    /** Nach jeder Änderung am Datenmodell: der Core kann dabei Vorgabetexte umgeschrieben haben. */
    onchange?: () => void
  }

  const { path, onchange }: Props = $props()
  const model = $derived(MODELS.find((m) => m.value === path[0])?.value ?? null)
  const sub = $derived(path[1] ?? null)
  const hasStatus = (m: CustomModel) => m === "company" || m === "person"
</script>

{#if !model}
  <DataModelOverview />
{:else if sub === "status" && hasStatus(model)}
  {#key model}<StatusPage {model} />{/key}
{:else if sub && sub !== "status"}
  {#key `${model}/${sub}`}<FieldPage {model} fieldId={sub === "new" ? null : sub} {onchange} />{/key}
{:else}
  {#key model}<ModelFields {model} {onchange} />{/key}
{/if}
