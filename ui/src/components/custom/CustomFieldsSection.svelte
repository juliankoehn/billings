<script lang="ts">
  import { useApi, type CustomValues } from "../../lib/api/client"
  import type { CustomField } from "../../lib/api/generated/CustomField"
  import type { CustomModel } from "../../lib/api/generated/CustomModel"
  import type { SnapshotField } from "../../lib/api/generated/SnapshotField"
  import CustomFieldInput from "./CustomFieldInput.svelte"
  import { activeFields, displayValue, linkTargets, type LinkTarget } from "./values"

  interface Props {
    model: CustomModel
    fields: CustomField[]
    values: CustomValues
    readonly: boolean
    errors: Record<string, string>
    /** Bestehender Datensatz: leere Pflichtfelder sind als „fehlt“ markiert. */
    existing?: boolean
    /** Eingefrorene Werte eines gestellten Dokuments; ersetzen beim Lesen die aktuellen. */
    frozen?: SnapshotField[] | null
    class?: string
  }

  let { model, fields, values = $bindable(), readonly, errors, existing = false, frozen = null, class: className }: Props = $props()
  const api = useApi()
  const id = $props.id()

  const shown = $derived(activeFields(fields))
  const frozenShown = $derived(frozen?.filter((f) => f.model === model) ?? null)
  let links = $state<Partial<Record<CustomModel, LinkTarget[]>>>({})
  const requested = new Set<CustomModel>()

  $effect(() => {
    const targets = new Set(shown.flatMap((f) => (f.fieldType === "link" && f.linkModel ? [f.linkModel] : [])))
    for (const target of targets) {
      if (requested.has(target)) continue
      requested.add(target)
      void linkTargets(api, target).then((list) => (links[target] = list))
    }
  })

  // Ein Pflicht-Ja/Nein ohne Wert zeigt „Nein“: das ist eine gültige Antwort und wird so
  // gespeichert, statt als „fehlt“ zu gelten.
  $effect(() => {
    if (readonly) return
    for (const f of shown)
      if (f.fieldType === "boolean" && f.required && values[f.id] === undefined) values[f.id] = { type: "bool", value: false }
  })

  function set(fieldId: string, value: CustomValues[string] | undefined) {
    if (value === undefined) delete values[fieldId]
    else values[fieldId] = value
  }
</script>

{#if (frozenShown && readonly ? frozenShown.length : shown.length) > 0}
  <section class={["custom-fields", className]} aria-labelledby={`${id}-title`}>
    <h3 id={`${id}-title`}>Weitere Angaben</h3>
    {#if readonly}
      <dl>
        {#if frozenShown}
          {#each frozenShown as f (f.key)}
            <dt>{f.label}</dt>
            <dd>{f.value || "–"}</dd>
          {/each}
        {:else}
          {#each shown as f (f.id)}
            <dt>{f.label}</dt>
            <dd>{displayValue(f, values[f.id], f.linkModel ? links[f.linkModel] : [])}</dd>
          {/each}
        {/if}
      </dl>
    {:else}
      <div class="grid">
        {#each shown as f (f.id)}
          <CustomFieldInput
            field={f}
            value={values[f.id]}
            onchange={(v) => set(f.id, v)}
            error={errors[f.id]}
            showMissing={existing}
            links={f.linkModel ? (links[f.linkModel] ?? []) : []}
          />
        {/each}
      </div>
    {/if}
  </section>
{/if}

<style>
  .custom-fields {
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }
  h3 {
    margin: 0;
    font-size: 1rem;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(14rem, 1fr));
    gap: 1rem;
    align-items: start;
  }
  .grid > :global(.wide) {
    grid-column: 1 / -1;
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 0.35rem 1.5rem;
    margin: 0;
  }
  dt {
    color: var(--quiet);
  }
  dd {
    margin: 0;
  }
</style>
