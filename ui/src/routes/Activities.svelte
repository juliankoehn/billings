<script lang="ts">
  import { CheckIcon } from "@lucide/svelte"
  import { Button } from "@ui-sdk/svelte/button"
  import { Checkbox, CheckboxIndicator } from "@ui-sdk/svelte/checkbox"
  import { Input } from "@ui-sdk/svelte/input"
  import { Menu, MenuCheckboxItem, MenuContent, MenuItemIndicator, MenuTrigger } from "@ui-sdk/svelte/menu"
  import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/svelte/segmented-control"
  import { untrack } from "svelte"
  import TypeIcon from "../components/activity/TypeIcon.svelte"
  import ViewSwitcher from "../components/crm/ViewSwitcher.svelte"
  import ColumnPicker from "../components/custom/ColumnPicker.svelte"
  import CustomCells from "../components/custom/CustomCells.svelte"
  import CustomFilters from "../components/custom/CustomFilters.svelte"
  import CustomHeads from "../components/custom/CustomHeads.svelte"
  import { dueLabel, linkKey, loadLinkTargets, useActivities, type LinkTargetInfo } from "../lib/activities.svelte"
  import { toApiError, useApi } from "../lib/api/client"
  import type { Activity } from "../lib/api/generated/Activity"
  import type { ActivityBucket } from "../lib/api/generated/ActivityBucket"
  import { CustomList } from "../lib/customList.svelte"
  import { toast } from "../lib/toast"

  const api = useApi()
  const center = useActivities()
  const BUCKETS: { value: ActivityBucket; label: string }[] = [
    { value: "overdue", label: "Überfällig" },
    { value: "today", label: "Heute" },
    { value: "week", label: "Diese Woche" },
    { value: "planned", label: "Geplant" },
    { value: "done", label: "Erledigt" },
  ]
  let bucket = $state<ActivityBucket | null>(null)
  let query = $state("")
  let typeIds = $state<string[]>([])
  let rows = $state<Activity[]>([])
  let overdueIds = $state<Set<string>>(new Set())
  let targets = $state<Map<string, LinkTargetInfo>>(new Map())
  let loaded = $state(false)
  const custom = new CustomList(api, "activities")
  const shown = $derived(custom.apply(rows, (a) => a.id))
  const filtered = $derived(Boolean(query) || typeIds.length > 0 || custom.matching !== null)

  $effect(() => {
    void custom.load()
    void center.loadTypes()
    void api
      .activitiesCounts()
      .then((c) => (bucket ??= c.today === 0 && c.overdue > 0 ? "overdue" : "today"))
      .catch(() => (bucket ??= "today"))
  })

  $effect(() => {
    void center.version
    void loadLinkTargets(api).then((list) => (targets = new Map(list.map((t) => [t.key, t]))))
    untrack(() => void custom.refresh())
  })

  // Jede Anfrage bekommt eine Nummer; nur die jüngste darf die Liste setzen (Zeitraum, Typen,
  // Suche, Änderungen und der Minutentakt lösen neue aus).
  let request = 0

  $effect(() => {
    void center.version
    void center.minute
    const filter = { bucket, typeIds: [...typeIds], query: query.trim() || null }
    if (!bucket) return
    const mine = ++request
    void Promise.all([api.activitiesList(filter), api.activitiesList({ bucket: "overdue" })]).then(([list, overdue]) => {
      if (mine !== request) return
      rows = list
      overdueIds = new Set(overdue.map((a) => a.id))
      loaded = true
    }).catch(() => {
      // Bisheriger Stand bleibt; der nächste Minutentakt lädt erneut.
    })
  })

  const toggle = (id: string, on: boolean) => (typeIds = on ? [...typeIds.filter((x) => x !== id), id] : typeIds.filter((x) => x !== id))

  async function check(a: Activity, done: boolean) {
    try {
      await center.setDone(a, done)
    } catch (e) {
      toast(toApiError(e).message)
    }
  }
</script>

<header class="page-header">
  <h1>Aktivitäten</h1>
  <div class="actions">
    <Button data-variant="solid" aria-label="Neue Aktivität" onclick={() => center.openNew()}>+ Aktivität</Button>
  </div>
</header>

<div class="list-tools">
  <SegmentedControl aria-label="Zeitraum" bind:value={bucket as string | null}>
    <SegmentedControlIndicator />
    {#each BUCKETS as b (b.value)}<SegmentedControlItem value={b.value}>{b.label}</SegmentedControlItem>{/each}
  </SegmentedControl>
  <Input type="search" aria-label="Aktivitäten suchen" placeholder="Betreff oder Beschreibung" bind:value={query} class="search" />
  <Menu>
    <MenuTrigger aria-label={`Typ filtern${typeIds.length ? ` (${typeIds.length})` : ""}`}>Typ{typeIds.length ? ` (${typeIds.length})` : ""}</MenuTrigger>
    <MenuContent>
      {#each center.types as t (t.id)}
        <MenuCheckboxItem value={t.id} checked={typeIds.includes(t.id)} onCheckedChange={(on) => toggle(t.id, on === true)}>
          <MenuItemIndicator keepMounted><CheckIcon size={14} aria-hidden="true" /></MenuItemIndicator>
          {t.name}
        </MenuCheckboxItem>
      {/each}
    </MenuContent>
  </Menu>
  <ViewSwitcher {custom} />
  {#if custom.active.length}<ColumnPicker {custom} />{/if}
  <CustomFilters {custom} />
</div>

<table class="data activities" aria-label="Aktivitäten">
  <thead>
    <tr><th class="check"><span class="sr-only">Erledigt</span></th><th>Betreff</th><th>Fällig</th><th>Verknüpft mit</th><CustomHeads {custom} /></tr>
  </thead>
  <tbody>
    {#each shown as a (a.id)}
      {@const type = center.typeOf(a.typeId)}
      <tr data-done={a.doneAt ? "" : undefined}>
        <td class="check">
          <Checkbox checked={a.doneAt !== null} aria-label={`${a.subject} erledigt`} onCheckedChange={(on) => check(a, on === true)}>
            <CheckboxIndicator><CheckIcon size={12} aria-hidden="true" /></CheckboxIndicator>
          </Checkbox>
        </td>
        <td>
          <span class="subject">
            <TypeIcon {type} />
            <button type="button" class="link-button" aria-label={`Aktivität ${a.subject}`} onclick={() => center.openEdit(a)}>{a.subject}</button>
          </span>
        </td>
        <td><span class="due" data-overdue={overdueIds.has(a.id) ? "" : undefined}>{dueLabel(a)}</span></td>
        <td>
          {#each a.links as l, i (linkKey(l))}
            {@const t = targets.get(linkKey(l))}
            {#if i}{", "}{/if}{#if t}<a class="plain" href={t.href}>{t.label}</a>{/if}
          {/each}
        </td>
        <CustomCells {custom} id={a.id} />
      </tr>
    {:else}
      {#if loaded}
        <tr>
          <td colspan={4 + custom.columns.length} class="empty">
            {#if filtered}Keine Aktivitäten gefunden.{:else if bucket === "done"}Noch nichts erledigt.{:else}Nichts geplant. Mit „+ Aktivität“ planst du die nächste.{/if}
          </td>
        </tr>
      {/if}
    {/each}
  </tbody>
</table>

<style>
  .actions {
    display: flex;
    gap: 0.5rem;
  }
  .check {
    width: 2.5rem;
  }
  .subject {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
  }
  .link-button {
    all: unset;
    cursor: pointer;
    font-weight: 600;
  }
  .link-button:hover {
    text-decoration: underline;
  }
  .link-button:focus-visible {
    outline: 2px solid var(--ink);
    outline-offset: 2px;
  }
  tr[data-done] .link-button {
    color: var(--quiet);
    text-decoration: line-through;
  }
  .due[data-overdue] {
    color: var(--alert);
    font-weight: 600;
  }
  table :global(td.empty) {
    padding-block: 2.5rem;
    text-align: center;
    color: var(--quiet);
  }
</style>
