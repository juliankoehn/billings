<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { DateInput } from "@ui-sdk/svelte/date-input"
  import { Field, FieldLabel } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/svelte/segmented-control"
  import { selectableTypes, useActivities } from "../../lib/activities.svelte"
  import { toApiError, useApi } from "../../lib/api/client"
  import type { ActivityLink } from "../../lib/api/generated/ActivityLink"
  import { todayIso } from "../../lib/format"
  import { iconFor } from "./icons"

  interface Props {
    links: ActivityLink[]
  }

  const { links }: Props = $props()
  const api = useApi()
  const center = useActivities()
  const types = $derived(selectableTypes(center.types))
  let typeId = $state<string | null>(null)
  let subject = $state("")
  let dueDate = $state<string | null>(todayIso())
  let error = $state<string | null>(null)
  let busy = $state(false)
  const current = $derived(typeId && types.some((t) => t.id === typeId) ? typeId : (types[0]?.id ?? null))

  async function plan(event: SubmitEvent) {
    event.preventDefault()
    busy = true
    error = null
    try {
      await api.activitiesCreate({ typeId: current, subject, description: "", dueDate, done: false, links: $state.snapshot(links) })
      subject = ""
      center.changed()
    } catch (e) {
      const err = toApiError(e)
      error = err.issues.map((i) => i.message).join(" · ") || err.message
    } finally {
      busy = false
    }
  }

  function more() {
    center.openNew({ typeId: current ?? undefined, subject, dueDate: dueDate ?? undefined, links: $state.snapshot(links) })
    subject = ""
  }
</script>

<form class="plan" aria-label="Aktivität planen" onsubmit={plan}>
  <h2 class="plan-title">Aktivität planen</h2>
  <SegmentedControl aria-label="Typ" value={current} onValueChange={(v) => (typeId = v)} class="type-bar">
    <SegmentedControlIndicator />
    {#each types as t (t.id)}
      {@const Icon = iconFor(t.icon)}
      <SegmentedControlItem value={t.id} aria-label={t.name} title={t.name} data-crm-color={t.color}><Icon size={16} aria-hidden="true" /></SegmentedControlItem>
    {/each}
  </SegmentedControl>
  <div class="row">
    <Field class="subject">
      <FieldLabel class="sr-only">Betreff</FieldLabel>
      <Input bind:value={subject} placeholder={center.typeOf(current ?? "")?.name ?? "Betreff"} autocomplete="off" />
    </Field>
    <Field class="date">
      <FieldLabel class="sr-only">Datum</FieldLabel>
      <DateInput locale="de-DE" bind:value={dueDate} />
    </Field>
    <Button type="submit" data-variant="solid" disabled={busy}>Planen</Button>
    <Button type="button" onclick={more}>Mehr</Button>
  </div>
  {#if error}<p class="bad" role="alert">{error}</p>{/if}
</form>

<style>
  .plan {
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
    padding: 0.9rem 1rem 1rem;
    border: var(--frame);
    background: var(--paper);
  }
  .plan-title {
    margin: 0;
    font-size: 1rem;
  }
  .plan :global(.type-bar) {
    display: inline-flex;
    align-self: flex-start;
  }
  .plan :global(.type-bar [data-slot="segmented-control-item"]) {
    color: var(--crm-color, var(--ink));
    padding-inline: 0.65rem;
  }
  .plan :global(.type-bar [data-slot="segmented-control-item"][data-checked]) {
    color: var(--paper);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
  }
  .row :global(.subject) {
    flex: 1 1 14rem;
  }
  .row :global(.date) {
    flex: 0 0 auto;
  }
  .bad {
    margin: 0;
    color: var(--alert);
  }
</style>
