<script lang="ts">
  import { ArrowDownIcon, ArrowUpIcon, ChevronDownIcon, ChevronLeftIcon, GripVerticalIcon, HistoryIcon, LockIcon, PlusIcon, XIcon } from "@lucide/svelte"
  import { Button } from "@ui-sdk/svelte/button"
  import { Collapsible, CollapsiblePanel, CollapsibleTrigger } from "@ui-sdk/svelte/collapsible"
  import { Drawer, DrawerBackdrop, DrawerClose, DrawerContent, DrawerDescription, DrawerTitle } from "@ui-sdk/svelte/drawer"
  import { toApiError, useApi } from "../../lib/api/client"
  import type { CustomField } from "../../lib/api/generated/CustomField"
  import type { CustomModel } from "../../lib/api/generated/CustomModel"
  import type { Revision } from "../../lib/api/generated/Revision"
  import type { SystemField } from "../../lib/api/generated/SystemField"
  import { useRouter } from "../../lib/router.svelte"
  import { toast } from "../../lib/toast"
  import FieldConfirm from "./FieldConfirm.svelte"
  import { FieldOrderRow, FieldOrderRowHandle, FieldOrderRows } from "./field-order"
  import { TYPE_LABEL, modelLabel } from "./labels"
  import RevisionList from "./RevisionList.svelte"
  import { claimPageFocus } from "./page-focus"

  const STATUS_NOTE = {
    damaged: {
      badge: "Beschädigt",
      text: "Die Spalte fehlt in der Datenbank. Das Feld ist in Formularen und Listen ausgeblendet und lässt sich nicht ändern.",
    },
    unsupported: {
      badge: "Nicht unterstützt",
      text: "Diesen Feldtyp kennt diese Version von Billings nicht. Das Feld wird nur angezeigt.",
    },
  } as const

  interface Props {
    model: CustomModel
    onchange?: () => void
  }

  const { model, onchange }: Props = $props()
  const api = useApi()
  const router = useRouter()
  const base = $derived(`#/settings/datamodel/${model}`)
  const hasStatus = $derived(model === "company" || model === "person")

  let system = $state<SystemField[]>([])
  let fields = $state<CustomField[]>([])
  let order = $state<string[]>([])
  let revisions = $state<Revision[]>([])
  let busy = $state(false)
  let historyOpen = $state(false)
  let confirm = $state<FieldConfirm>()
  let root = $state<HTMLElement>()

  const active = $derived(fields.filter((f) => f.status !== "archived"))
  const archived = $derived(fields.filter((f) => f.status === "archived"))
  const byId = $derived(new Map(fields.map((f) => [f.id, f])))
  const readOnly = (f: CustomField) => f.status === "damaged" || f.status === "unsupported"
  // Firmen- und Kontaktfelder können in älteren Revisionen als gemeinsame Sicht `customer` stehen.
  const ownRevisions = $derived(revisions.filter((r) => r.model === model || (hasStatus && r.model === "customer")))

  async function load() {
    const [sys, list, revs] = await Promise.all([api.customSystemFields(model), api.customFields(model), api.customRevisions()])
    system = sys
    fields = list
    order = list.filter((f) => f.status !== "archived").map((f) => f.id)
    revisions = revs
  }

  $effect(() => {
    load()
      .catch((e) => toast(toApiError(e).message))
      .finally(() => void claimPageFocus(root))
  })

  async function run(action: () => Promise<void>) {
    busy = true
    try {
      await action()
    } catch (e) {
      toast(toApiError(e).message)
    } finally {
      busy = false
      await load().catch(() => {})
      onchange?.()
    }
  }

  function commitOrder(next: string[]) {
    const queue = [...next]
    const all = [...fields].sort((a, b) => a.position - b.position).map((f) => (f.status === "archived" ? f.id : queue.shift()!))
    order = next
    void run(() => api.customFieldsReorder(model, all))
  }

  function move(id: string, delta: number) {
    const i = order.indexOf(id)
    const j = i + delta
    if (i < 0 || j < 0 || j >= order.length) return
    const next = [...order]
    ;[next[i], next[j]] = [next[j], next[i]]
    commitOrder(next)
  }

  function restore(f: CustomField) {
    void run(async () => {
      await api.customFieldRestore(f.id)
      toast(`Feld „${f.label}“ wiederhergestellt`)
    })
  }

  function undo(nr: number) {
    void run(async () => {
      await api.customRevisionUndo(nr)
      toast("Änderung zurückgenommen")
    })
  }

  const yes = (b: boolean) => (b ? "Ja" : "–")
</script>

<div class="dm-page model-page" bind:this={root}>
  <a class="back" href="#/settings/datamodel"><ChevronLeftIcon aria-hidden="true" class="icon" />Datenmodell</a>
  <header class="model-header">
    <h2 class="section-title" tabindex="-1">{modelLabel(model)}</h2>
    <div class="model-actions">
      <Button type="button" data-variant="solid" onclick={() => router.navigate(`${base}/new`)}><PlusIcon aria-hidden="true" />Feld hinzufügen</Button>
      <Button type="button" onclick={() => (historyOpen = true)}><HistoryIcon aria-hidden="true" />Verlauf</Button>
    </div>
  </header>

  <table class="data fields" aria-label="Felder">
    <thead>
      <tr>
        <th>Name</th><th>Typ</th><th>Pflicht</th><th>Auf Dokumenten</th><th>Herkunft</th><th><span class="sr-only">Aktionen</span></th>
      </tr>
    </thead>
    <tbody aria-label="Systemfelder">
      {#each system as s (s.key)}
        {@const editable = hasStatus && s.key === "status"}
        <tr class="system" data-editable={editable ? "" : undefined}>
          <td>
            <span class="name">
              {#if editable}
                <span class="icon"></span><a href={`${base}/status`} class="label">{s.label}</a>
              {:else}
                <LockIcon aria-hidden="true" class="icon lock" /><span class="label">{s.label}</span><span class="sr-only">gesperrt</span>
              {/if}
            </span>
          </td>
          <td>{s.fieldType ? TYPE_LABEL[s.fieldType] : "Zusammengesetzt"}</td>
          <td>{#if s.required}Ja{:else if s.hint}<span class="hint">{s.hint}</span>{:else}–{/if}</td>
          <td>–</td>
          <td>System</td>
          <td></td>
        </tr>
      {/each}
    </tbody>
    <FieldOrderRows
      aria-label="Eigene Felder"
      value={order}
      onValueChange={(next) => commitOrder(next)}
      label={(id: string) => byId.get(id)?.label}
      locked={(id: string) => { const f = byId.get(id); return !f || readOnly(f) || busy }}
    >
      {#snippet children(state)}
        {#each state.order as id, index (id)}
          {@const f = byId.get(id)}
          {#if f}
            <FieldOrderRow value={id} data-status={f.status}>
              <td>
                <span class="name">
                  {#if readOnly(f)}
                    <span class="icon"></span>
                    <span class="label">{f.label}</span>
                  {:else}
                    <FieldOrderRowHandle value={id} class="handle"><GripVerticalIcon class="icon" /></FieldOrderRowHandle>
                    <a href={`${base}/${f.id}`} class="label">{f.label}</a>
                  {/if}
                </span>
                <code class="key">{f.key}</code>
                {#if f.status === "damaged" || f.status === "unsupported"}
                  <span class="note"><span class="badge">{STATUS_NOTE[f.status].badge}</span> {STATUS_NOTE[f.status].text}</span>
                {/if}
              </td>
              <td>{TYPE_LABEL[f.fieldType]}</td>
              <td>{yes(f.required)}</td>
              <td>{model === "article" || model === "activity" ? "–" : yes(f.showOnDocuments)}</td>
              <td>Eigen</td>
              <td>
                <span class="row-actions">
                  {#if readOnly(f)}
                    {#if f.status === "damaged"}
                      <Button type="button" class="quiet-button" aria-label={`${f.label} endgültig löschen…`} disabled={busy} onclick={() => confirm?.remove(f)}>Endgültig löschen…</Button>
                    {/if}
                  {:else}
                    <Button type="button" class="quiet-button icon-button" aria-label={`${f.label} nach oben`} disabled={busy || index === 0} onclick={() => move(id, -1)}><ArrowUpIcon aria-hidden="true" /></Button>
                    <Button type="button" class="quiet-button icon-button" aria-label={`${f.label} nach unten`} disabled={busy || index === state.order.length - 1} onclick={() => move(id, 1)}><ArrowDownIcon aria-hidden="true" /></Button>
                    <Button type="button" class="quiet-button" aria-label={`${f.label} archivieren`} disabled={busy} onclick={() => confirm?.archive(f)}>Archivieren</Button>
                  {/if}
                </span>
              </td>
            </FieldOrderRow>
          {/if}
        {/each}
      {/snippet}
    </FieldOrderRows>
  </table>
  {#if !active.length}<p class="muted empty">Noch keine eigenen Felder.</p>{/if}

  {#if archived.length}
    <Collapsible class="archived">
      <CollapsibleTrigger class="section-trigger">
        Archiviert ({archived.length})<ChevronDownIcon aria-hidden="true" class="icon chevron" />
      </CollapsibleTrigger>
      <CollapsiblePanel>
        <ul class="archived-list" aria-label="Archivierte Felder">
          {#each archived as f (f.id)}
            <li>
              <span class="main">
                <span class="label">{f.label}</span>
                <span class="meta">{TYPE_LABEL[f.fieldType]} · <code>{f.key}</code></span>
              </span>
              <span class="row-actions">
                <Button type="button" class="quiet-button" aria-label={`${f.label} wiederherstellen`} disabled={busy} onclick={() => restore(f)}>Wiederherstellen</Button>
                <Button type="button" class="quiet-button" aria-label={`${f.label} endgültig löschen…`} disabled={busy} onclick={() => confirm?.remove(f)}>Endgültig löschen…</Button>
              </span>
            </li>
          {/each}
        </ul>
      </CollapsiblePanel>
    </Collapsible>
  {/if}
</div>

<Drawer bind:open={historyOpen} side="right">
  <DrawerBackdrop class="history-backdrop" />
  <DrawerContent class="history-drawer">
    <div class="history-head">
      <DrawerTitle>Verlauf</DrawerTitle>
      <DrawerClose class="quiet-button icon-button" aria-label="Schließen"><XIcon aria-hidden="true" /></DrawerClose>
    </div>
    <DrawerDescription class="muted">Änderungen an den Feldern von {modelLabel(model)}.</DrawerDescription>
    <div class="history-scroll">
      <RevisionList revisions={ownRevisions} {busy} onundo={undo} />
    </div>
  </DrawerContent>
</Drawer>

<FieldConfirm bind:this={confirm} onbusy={(b) => (busy = b)} ondone={() => { void load().catch(() => {}); onchange?.() }} />

<style>
  .model-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    flex-wrap: wrap;
    margin-bottom: 1rem;
  }
  .model-header :global(.section-title) {
    margin: 0;
  }
  .model-actions {
    display: flex;
    gap: 0.5rem;
  }
  .model-actions :global(svg) {
    width: 1rem;
    height: 1rem;
  }
  .fields {
    width: 100%;
  }
  .model-page :global(.icon) {
    width: 1rem;
    height: 1rem;
    flex: none;
  }
  .name {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
  }
  .label {
    font-weight: 600;
  }
  .system {
    color: var(--quiet);
  }
  .hint {
    font-size: 0.85rem;
  }
  .system .label {
    font-weight: 500;
  }
  .system[data-editable] .label {
    color: var(--ink);
    font-weight: 600;
  }
  .key {
    display: block;
    margin-inline-start: 1.45rem;
    font-size: 0.8rem;
    color: var(--quiet);
  }
  .note {
    display: block;
    margin-inline-start: 1.45rem;
    font-size: 0.85rem;
  }
  .badge {
    font-weight: 600;
    color: var(--alert);
  }
  .row-actions {
    display: flex;
    gap: 0.25rem;
    justify-content: flex-end;
    align-items: center;
  }
  .model-page :global([data-slot="field-order-handle"]) {
    display: inline-flex;
    cursor: grab;
    color: var(--quiet);
    touch-action: none;
  }
  .model-page :global([data-slot="field-order-item"]) {
    user-select: none;
    background: var(--paper);
  }
  .model-page :global([data-slot="field-order-item"][data-grabbed]) {
    transform: translate(var(--drag-x, 0), var(--drag-y, 0));
    position: relative;
    z-index: 1;
    box-shadow: 0 8px 20px -10px rgb(20 20 20 / 0.4);
  }
  .empty {
    margin: 0.5rem 0 0;
  }
  .model-page :global(.archived) {
    margin-top: 1.5rem;
  }
  .model-page :global(.section-trigger) {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    font-weight: 600;
  }
  .model-page :global(.section-trigger[data-open] .chevron) {
    transform: rotate(180deg);
  }
  .archived-list {
    list-style: none;
    margin: 0.5rem 0 0;
    padding: 0;
    border: var(--frame);
    background: var(--paper);
  }
  .archived-list li {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    min-height: 2.5rem;
    padding: 0.35rem 0.6rem;
    border-bottom: 1px solid var(--rule-soft);
  }
  .archived-list li:last-child {
    border-bottom: none;
  }
  .archived-list .row-actions {
    margin-inline-start: auto;
  }
  .main {
    display: grid;
    gap: 0.1rem;
  }
  .meta {
    font-size: 0.85rem;
    color: var(--quiet);
  }
  :global(.history-drawer) {
    width: min(34rem, 100vw);
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    padding: 1.25rem;
    background: var(--paper);
    border-inline-start: var(--frame);
  }
  :global(.history-backdrop) {
    background: rgb(20 20 20 / 0.25);
  }
  .history-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .history-head :global([data-slot="drawer-title"]) {
    margin: 0;
    font-size: 1.25rem;
  }
  .history-scroll {
    overflow-y: auto;
    min-height: 0;
    flex: 1;
  }
</style>
