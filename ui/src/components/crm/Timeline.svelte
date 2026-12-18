<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/svelte/segmented-control"
  import {
    Timeline,
    TimelineConnector,
    TimelineDescription,
    TimelineItem,
    TimelineMarker,
    TimelineTime,
    TimelineTitle,
  } from "@ui-sdk/svelte/timeline"
  import { onMount, untrack } from "svelte"
  import { useActivities } from "../../lib/activities.svelte"
  import { toApiError, useApi } from "../../lib/api/client"
  import type { CustomField } from "../../lib/api/generated/CustomField"
  import type { TimelineEntry } from "../../lib/api/generated/TimelineEntry"
  import { changeFieldLabel, formatDateTime, matchesFilter, paragraphs, SOURCE_LABELS, type TimelineFilter } from "../../lib/crm"
  import { formatDate, formatMoney } from "../../lib/format"

  interface Props {
    customerId: string
    includeContacts: boolean
    /** Namen und Links der Kontakte, deren Einträge mit erscheinen. */
    people?: Map<string, { name: string; href: string }>
    /** Erhöhen lädt die Zeitleiste neu (z. B. nach Status- oder Tag-Änderung). */
    version?: number
  }

  const PAGE = 20
  const { customerId, includeContacts, people = new Map(), version = 0 }: Props = $props()
  const api = useApi()
  const center = useActivities()
  let entries = $state<TimelineEntry[]>([])
  let fields = $state<CustomField[]>([])
  let filter = $state<TimelineFilter>("all")
  let hasMore = $state(false)
  let busy = $state(false)
  let error = $state<string | null>(null)

  const shown = $derived(entries.filter((e) => matchesFilter(e, filter)))

  /** Cursor der zuletzt vom Server gelieferten Seite. */
  let cursor = $state<string | null>(null)

  async function load() {
    busy = true
    error = null
    try {
      const page = await api.timelineForCustomer(customerId, includeContacts, PAGE)
      entries = page.entries
      cursor = page.nextCursor
      hasMore = page.nextCursor !== null
    } catch (e) {
      error = toApiError(e).message
    } finally {
      busy = false
    }
  }

  async function more() {
    if (!cursor) return
    busy = true
    try {
      const page = await api.timelineForCustomer(customerId, includeContacts, PAGE, cursor)
      const known = new Set(entries.map(keyOf))
      entries = [...entries, ...page.entries.filter((e) => !known.has(keyOf(e)))].sort(newestFirst)
      cursor = page.nextCursor
      hasMore = page.nextCursor !== null
    } catch (e) {
      error = toApiError(e).message
    } finally {
      busy = false
    }
  }

  const newestFirst = (a: TimelineEntry, b: TimelineEntry) => Date.parse(b.at) - Date.parse(a.at)

  onMount(async () => {
    const [company, person] = await Promise.all([api.customFields("company"), api.customFields("person")])
    fields = [...company, ...person]
  })

  $effect(() => {
    void version
    void center.version
    void customerId
    untrack(() => void load())
  })

  const keyOf = (e: TimelineEntry) => {
    switch (e.kind) {
      case "activity":
        return `activity-${e.activityId}`
      case "change":
        return `change-${e.changeId}`
      case "invoiceIssued":
      case "invoicePaid":
      case "invoiceCancelled":
        return `${e.kind}-${e.invoiceId}`
      default:
        return `${e.kind}-${e.offerId}`
    }
  }
  const invoiceLabel = (n: string | null) => (n ? `Rechnung ${n}` : "Rechnung")
  const offerLabel = (n: string | null) => (n ? `Angebot ${n}` : "Angebot")
  const OFFER_VERB = { offerCreated: "erstellt", offerAccepted: "angenommen", offerRejected: "abgelehnt" } as const
  async function openActivity(id: string) {
    try {
      center.openEdit(await api.activitiesGet(id))
    } catch (e) {
      error = toApiError(e).message
    }
  }
  const other = (e: TimelineEntry) => (e.customerId !== customerId ? people.get(e.customerId) : undefined)
</script>

<section class="timeline" aria-labelledby="timeline-title">
  <h2 id="timeline-title" class="title">Verlauf</h2>

  <SegmentedControl aria-label="Verlauf filtern" bind:value={filter as string | null} class="chips">
    <SegmentedControlIndicator />
    <SegmentedControlItem value="all">Alle</SegmentedControlItem>
    <SegmentedControlItem value="activities">Aktivitäten</SegmentedControlItem>
    <SegmentedControlItem value="invoices">Rechnungen</SegmentedControlItem>
    <SegmentedControlItem value="offers">Angebote</SegmentedControlItem>
    <SegmentedControlItem value="changes">Änderungen</SegmentedControlItem>
  </SegmentedControl>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <Timeline aria-label="Verlauf" class="entries">
    {#each shown as e (keyOf(e))}
      {@const person = other(e)}
      <TimelineItem>
        <TimelineMarker data-kind={e.kind} />
        <TimelineConnector />
        <TimelineTitle>
          {#if e.kind === "activity"}
            <button type="button" class="activity-link" onclick={() => openActivity(e.activityId)}>{e.subject}</button>
          {:else if e.kind === "invoiceIssued"}
            <a href={`#/invoices/${e.invoiceId}`}>{invoiceLabel(e.number)}</a> gestellt
          {:else if e.kind === "invoicePaid"}
            <a href={`#/invoices/${e.invoiceId}`}>{invoiceLabel(e.number)}</a> bezahlt
          {:else if e.kind === "invoiceCancelled"}
            <a href={`#/invoices/${e.invoiceId}`}>{invoiceLabel(e.number)}</a> storniert
          {:else if e.kind === "change"}
            {changeFieldLabel(e.field, fields)}
          {:else}
            <a href={`#/offers/${e.offerId}`}>{offerLabel(e.number)}</a> {OFFER_VERB[e.kind]}
          {/if}
          {#if person}<span class="who"> · <a href={person.href}>{person.name}</a></span>{/if}
        </TimelineTitle>
        <TimelineTime datetime={e.at}>{formatDateTime(e.at)}</TimelineTime>
        <TimelineDescription>
          <div class="body" data-kind={e.kind}>
            {#if e.kind === "activity"}
              {#each paragraphs(e.description) as p, i (i)}<p class="note-body">{p}</p>{/each}
            {:else if e.kind === "change"}
              {#if e.field === "created"}
                <span>{e.newValue}</span>
              {:else}
                {#if e.oldValue}<span class="old">{e.oldValue}</span> → {/if}<span class="new">{e.newValue || "entfernt"}</span>
              {/if}
              <small class="source">{SOURCE_LABELS[e.source]}</small>
            {:else if e.kind === "invoiceCancelled"}
              {#if e.cancellationId}<a href={`#/invoices/${e.cancellationId}`}>{invoiceLabel(e.cancellationNumber)}</a>{/if}
              {formatMoney(e.gross)}
            {:else if e.kind === "invoicePaid"}
              {formatMoney(e.gross)}{#if e.paidOn}, am {formatDate(e.paidOn)}{/if}
            {:else if e.kind === "invoiceIssued"}
              {formatMoney(e.gross)} vom {formatDate(e.invoiceDate)}
            {:else}
              {e.title ? `${e.title} · ` : ""}{formatMoney(e.gross)}
            {/if}
          </div>
        </TimelineDescription>
      </TimelineItem>
    {/each}
  </Timeline>
  {#if !busy && shown.length === 0}<p class="empty">Keine Einträge.</p>{/if}
  {#if hasMore}
    <Button class="more" disabled={busy} onclick={more}>Mehr laden</Button>
  {/if}
</section>

<style>
  .timeline {
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
    min-width: 0;
  }
  .title {
    font-size: 1.15rem;
    margin: 0;
  }
  .timeline :global([data-slot="timeline"]) {
    list-style: none;
    margin: 0.5rem 0 0;
    padding: 0;
  }
  .timeline :global([data-slot="timeline-item"]) {
    position: relative;
    display: grid;
    grid-template-columns: 1.25rem 1fr;
    column-gap: 0.6rem;
    padding-bottom: 1.1rem;
  }
  .timeline :global([data-slot="timeline-item"]:focus-visible) {
    outline: 2px solid var(--ink);
    outline-offset: 2px;
  }
  .timeline :global([data-slot="timeline-marker"]) {
    grid-column: 1;
    grid-row: 1;
    width: 0.7rem;
    height: 0.7rem;
    margin: 0.35rem auto 0;
    border-radius: 50%;
    background: var(--quiet);
  }
  .timeline :global([data-slot="timeline-marker"][data-kind="activity"]) {
    background: var(--ink);
  }
  .timeline :global([data-slot="timeline-marker"][data-kind^="invoice"]),
  .timeline :global([data-slot="timeline-marker"][data-kind^="offer"]) {
    background: var(--band);
    box-shadow: 0 0 0 1.5px var(--ink);
  }
  .timeline :global([data-slot="timeline-connector"]) {
    position: absolute;
    left: calc(0.625rem - 1px);
    top: 1.25rem;
    bottom: 0.1rem;
    width: 2px;
    background: var(--rule-soft);
  }
  .timeline :global([data-slot="timeline-item"]:last-child [data-slot="timeline-connector"]) {
    display: none;
  }
  .timeline :global([data-slot="timeline-title"]) {
    grid-column: 2;
    font-weight: 600;
  }
  .timeline :global([data-slot="timeline-time"]) {
    grid-column: 2;
    font-size: 0.8rem;
    color: var(--quiet);
  }
  .timeline :global([data-slot="timeline-description"]) {
    grid-column: 2;
    margin-top: 0.2rem;
  }
  .activity-link {
    all: unset;
    cursor: pointer;
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  .activity-link:focus-visible {
    outline: 2px solid var(--ink);
    outline-offset: 2px;
  }
  .who {
    font-weight: 400;
  }
  .note-body {
    margin: 0 0 0.4rem;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .old {
    color: var(--quiet);
    text-decoration: line-through;
  }
  .source {
    margin-inline-start: 0.5rem;
    font-size: 0.75rem;
    color: var(--quiet);
  }
  .empty {
    color: var(--quiet);
  }
  .error {
    color: var(--alert);
  }
</style>
