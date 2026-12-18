<script lang="ts">
  import { CheckIcon } from "@lucide/svelte"
  import { Checkbox, CheckboxIndicator } from "@ui-sdk/svelte/checkbox"
  import { dueLabel, useActivities } from "../../lib/activities.svelte"
  import { toApiError, useApi } from "../../lib/api/client"
  import type { Activity } from "../../lib/api/generated/Activity"
  import type { ActivityLink } from "../../lib/api/generated/ActivityLink"
  import { toast } from "../../lib/toast"
  import TypeIcon from "./TypeIcon.svelte"

  interface Props {
    entity: ActivityLink
  }

  const { entity }: Props = $props()
  const api = useApi()
  const center = useActivities()
  const uid = $props.id()
  let items = $state<Activity[]>([])
  let overdue = $state<Set<string>>(new Set())
  let loaded = $state(false)

  let request = 0

  $effect(() => {
    void center.version
    void center.minute
    const e = $state.snapshot(entity)
    const mine = ++request
    void Promise.all([api.activitiesFocus(e), api.activitiesList({ bucket: "overdue", entity: e })]).then(([list, late]) => {
      if (mine !== request) return
      items = list
      overdue = new Set(late.map((a) => a.id))
      loaded = true
    }).catch(() => {
      // Bisheriger Stand bleibt; der nächste Minutentakt lädt erneut.
    })
  })

  async function check(a: Activity) {
    try {
      await center.setDone(a, true)
    } catch (e) {
      toast(toApiError(e).message)
    }
  }
</script>

<section class="focus" aria-labelledby={`${uid}-title`}>
  <h2 id={`${uid}-title`} class="title">Fokus</h2>
  <ul aria-label="Fokus" class="focus-list">
    {#each items as a (a.id)}
      <li data-overdue={overdue.has(a.id) ? "" : undefined}>
        <Checkbox checked={false} aria-label={`${a.subject} erledigt`} onCheckedChange={(on) => { if (on) void check(a) }}>
          <CheckboxIndicator><CheckIcon size={12} aria-hidden="true" /></CheckboxIndicator>
        </Checkbox>
        <TypeIcon type={center.typeOf(a.typeId)} />
        <button type="button" class="subject" onclick={() => center.openEdit(a)}>{a.subject}</button>
        <span class="due">{dueLabel(a)}{#if overdue.has(a.id)}<span class="sr-only"> (überfällig)</span>{/if}</span>
      </li>
    {/each}
  </ul>
  {#if loaded && !items.length}<p class="empty">Nichts geplant.</p>{/if}
</section>

<style>
  .focus {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }
  .title {
    font-size: 1.15rem;
    margin: 0;
  }
  .focus-list {
    list-style: none;
    margin: 0;
    padding: 0;
    border-top: 1px solid var(--rule-soft);
  }
  li {
    display: grid;
    grid-template-columns: auto auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 0.6rem;
    padding: 0.55rem 0.25rem;
    border-bottom: 1px solid var(--rule-soft);
  }
  li[data-overdue] {
    background: var(--alert-tint);
  }
  li[data-overdue] .due {
    color: var(--alert);
    font-weight: 600;
  }
  .subject {
    all: unset;
    cursor: pointer;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .subject:hover {
    text-decoration: underline;
  }
  .subject:focus-visible {
    outline: 2px solid var(--ink);
    outline-offset: 2px;
  }
  .due {
    font-size: 0.85rem;
    color: var(--quiet);
    white-space: nowrap;
  }
  .empty {
    margin: 0;
    color: var(--quiet);
  }
</style>
