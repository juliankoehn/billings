<script lang="ts">
  import { ArrowDownIcon, ArrowUpIcon, ChevronDownIcon, GripVerticalIcon, LockIcon } from "@lucide/svelte"
  import {
    AlertDialog,
    AlertDialogBackdrop,
    AlertDialogClose,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogTitle,
  } from "@ui-sdk/svelte/alert-dialog"
  import { Button } from "@ui-sdk/svelte/button"
  import { Collapsible, CollapsiblePanel, CollapsibleTrigger } from "@ui-sdk/svelte/collapsible"
  import { Tabs, TabsList, TabsPanel, TabsTab } from "@ui-sdk/svelte/tabs"
  import { toApiError, useApi } from "../../lib/api/client"
  import type { CustomField } from "../../lib/api/generated/CustomField"
  import type { CustomModel } from "../../lib/api/generated/CustomModel"
  import type { FieldUsage } from "../../lib/api/generated/FieldUsage"
  import type { Revision } from "../../lib/api/generated/Revision"
  import { toast } from "../../lib/toast"
  import FieldDialog from "./FieldDialog.svelte"
  import { FieldOrder, FieldOrderHandle, FieldOrderItem } from "./field-order"
  import { MODELS, TYPE_LABEL } from "./labels"
  import RevisionList from "./RevisionList.svelte"
  import StatusOptionsEditor from "../crm/StatusOptionsEditor.svelte"
  import TagSettings from "../crm/TagSettings.svelte"

  const PEOPLE_FIELDS = [
    "Art", "Kundennummer", "Firma", "Vorname", "Nachname", "Position", "Straße und Hausnummer", "PLZ", "Ort", "Land",
    "E-Mail", "Telefon", "Mobil",
    "USt-IdNr.", "Leitweg-ID", "Notiz", "Steuerfall", "Zahlungsziel", "Zahlungsarten", "E-Rechnungsformat",
  ]
  const SYSTEM_FIELDS: Record<CustomModel, string[]> = {
    customer: PEOPLE_FIELDS,
    company: PEOPLE_FIELDS,
    person: PEOPLE_FIELDS,
    article: ["Bezeichnung", "Beschreibung", "Einheit", "Einzelpreis", "Steuersatz"],
    project: [
      "Empfänger", "Name", "Projektnummer", "Status", "Notizen", "Budget", "Budget in Stunden", "Abrechnungstakt",
      "Abrechenbar", "Beginn", "Ende", "Farbe", "Stundenaufstellung", "Stundensätze",
    ],
    offer: [
      "Angebotsnummer", "Empfänger", "Ansprechpartner", "Projekt", "Angebotsdatum", "Gültig bis", "Titel", "Einleitungstext",
      "Schlusstext", "Positionen", "Zahlungsplan",
    ],
    note: ["Titel", "Text", "Datum", "Verknüpfungen"],
    invoice: [
      "Rechnungsnummer", "Empfänger", "Ansprechpartner", "Projekt", "Rechnungsdatum", "Leistungszeitraum", "Zahlungsziel", "Fälligkeit",
      "Käuferreferenz", "Bestellnummer", "Einleitungstext", "Schlusstext", "Positionen", "Zahlungsarten",
    ],
  }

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
    /** Nach jeder Änderung am Datenmodell: der Core kann dabei Vorgabetexte umgeschrieben haben. */
    onchange?: () => void
  }

  const { onchange }: Props = $props()
  const api = useApi()
  let model = $state<string | null>("company")
  const current = $derived((model ?? "company") as CustomModel)
  let fields = $state<CustomField[]>([])
  let order = $state<string[]>([])
  let revisions = $state<Revision[]>([])
  let busy = $state(false)

  let dialogOpen = $state(false)
  let editing = $state<CustomField | null>(null)

  let askOpen = $state(false)
  let ask = $state<{ title: string; text: string; details: string[]; confirm: string; run: () => Promise<void> } | null>(null)
  let askAnswered = false

  const active = $derived(fields.filter((f) => f.status !== "archived"))
  const archived = $derived(fields.filter((f) => f.status === "archived"))
  const byId = $derived(new Map(fields.map((f) => [f.id, f])))
  const readOnly = (f: CustomField) => f.status === "damaged" || f.status === "unsupported"

  async function load() {
    const m = current
    const [list, revs] = await Promise.all([api.customFields(m), api.customRevisions()])
    if (m !== current) return
    fields = list
    order = list.filter((f) => f.status !== "archived").map((f) => f.id)
    revisions = revs
  }

  $effect(() => {
    void current
    load().catch((e) => toast(toApiError(e).message))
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
    void run(() => api.customFieldsReorder(current, all))
  }

  function move(id: string, delta: number) {
    const i = order.indexOf(id)
    const j = i + delta
    if (i < 0 || j < 0 || j >= order.length) return
    const next = [...order]
    ;[next[i], next[j]] = [next[j], next[i]]
    commitOrder(next)
  }

  function openDialog(field: CustomField | null) {
    editing = field
    dialogOpen = true
  }

  const count = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`

  function usageText(u: FieldUsage): string {
    const parts = [
      u.records && count(u.records, "Datensatz", "Datensätzen"),
      u.templates.length && count(u.templates.length, "Vorlage", "Vorlagen"),
      u.drafts.length && count(u.drafts.length, "Entwurf", "Entwürfen"),
      u.listViews && count(u.listViews, "Listenansicht", "Listenansichten"),
    ].filter((p): p is string => !!p)
    if (!parts.length) return "Das Feld wird nirgends verwendet."
    const list = parts.length === 1 ? parts[0] : `${parts.slice(0, -1).join(", ")} und ${parts[parts.length - 1]}`
    return `Wird in ${list} verwendet.`
  }

  async function askArchive(f: CustomField) {
    let usage: FieldUsage
    try {
      usage = await api.customFieldUsage(f.id)
    } catch (e) {
      toast(toApiError(e).message)
      return
    }
    ask = {
      title: `Feld „${f.label}“ archivieren?`,
      text: `${usageText(usage)} Archivierte Felder verschwinden aus Formularen, Listen und Filtern. Die Werte bleiben erhalten, das Feld lässt sich wiederherstellen.`,
      details: [...usage.templates, ...usage.drafts],
      confirm: "Archivieren",
      run: () => run(async () => {
        await api.customFieldArchive(f.id)
        toast(`Feld „${f.label}“ archiviert`)
      }),
    }
    askAnswered = false
    askOpen = true
  }

  function askDelete(f: CustomField) {
    ask = {
      title: `Feld „${f.label}“ endgültig löschen?`,
      text: "Die Werte werden gelöscht. Vorher wird eine Sicherung angelegt.",
      details: [],
      confirm: "Endgültig löschen",
      run: () => run(async () => {
        const rev = await api.customFieldDelete(f.id)
        toast(`Feld „${f.label}“ endgültig gelöscht`, {
          description: rev.backup ? `Sicherung ${rev.backup} im Ordner „backups“` : undefined,
        })
      }),
    }
    askAnswered = false
    askOpen = true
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

  function onAskChange(open: boolean, details: { returnValue?: string }) {
    if (open || askAnswered) return
    askAnswered = true
    if (details.returnValue === "confirm") void ask?.run()
  }
</script>

<section class="datamodel">
  <p class="intro muted">
    Eigene Felder erweitern Firmen, Kontakte, Projekte, Angebote, Rechnungen, Artikel und Notizen. Jede Änderung landet im Verlauf.
  </p>
  <Tabs bind:value={model} orientation="vertical" class="models">
    <TabsList aria-label="Modelle" class="model-list">
      {#each MODELS as m (m.value)}<TabsTab value={m.value}>{m.label}</TabsTab>{/each}
    </TabsList>

    {#each MODELS as m (m.value)}
      <TabsPanel value={m.value} class="model-panel">
        {#if current === m.value}
          {#if m.value === "company" || m.value === "person"}<StatusOptionsEditor model={m.value} />{/if}
          <h3 class="group">Systemfelder</h3>
          <ul class="fields system" aria-label="Systemfelder">
            {#each SYSTEM_FIELDS[m.value] as name (name)}
              <li>
                <LockIcon aria-hidden="true" class="icon" />
                <span class="label">{name}</span>
                <span class="locked">gesperrt</span>
              </li>
            {/each}
          </ul>

          <h3 class="group">Eigene Felder</h3>
          <FieldOrder class="fields own" aria-label="Eigene Felder" value={order} onValueChange={(next) => commitOrder(next)} label={(id: string) => byId.get(id)?.label} locked={(id: string) => { const f = byId.get(id); return !f || readOnly(f) || busy }}>
            {#snippet children(state)}
                {#each state.order as id, index (id)}
                  {@const f = byId.get(id)}
                  {#if f}
                    <FieldOrderItem value={id} data-status={f.status}>
                      {#if readOnly(f)}
                        <span class="icon handle-space"></span>
                      {:else}
                        <FieldOrderHandle value={id} class="handle"><GripVerticalIcon class="icon" /></FieldOrderHandle>
                      {/if}
                      <span class="main">
                        <span class="label">{f.label}</span>
                        <span class="meta">
                          {TYPE_LABEL[f.fieldType]} · <code>{f.key}</code>{f.required ? " · Pflicht" : ""}{f.showOnDocuments ? " · auf Dokumenten" : ""}
                        </span>
                        {#if f.status === "damaged" || f.status === "unsupported"}
                          <span class="note"><span class="badge">{STATUS_NOTE[f.status].badge}</span> {STATUS_NOTE[f.status].text}</span>
                        {/if}
                      </span>
                      <span class="row-actions">
                        {#if readOnly(f)}
                          {#if f.status === "damaged"}
                            <Button type="button" class="quiet-button" aria-label={`${f.label} endgültig löschen…`} disabled={busy} onclick={() => askDelete(f)}>Endgültig löschen…</Button>
                          {/if}
                        {:else}
                          <Button type="button" class="quiet-button icon-button" aria-label={`${f.label} nach oben`} disabled={busy || index === 0} onclick={() => move(id, -1)}><ArrowUpIcon aria-hidden="true" /></Button>
                          <Button type="button" class="quiet-button icon-button" aria-label={`${f.label} nach unten`} disabled={busy || index === state.order.length - 1} onclick={() => move(id, 1)}><ArrowDownIcon aria-hidden="true" /></Button>
                          <Button type="button" class="quiet-button" aria-label={`${f.label} bearbeiten`} onclick={() => openDialog(f)}>Bearbeiten</Button>
                          <Button type="button" class="quiet-button" aria-label={`${f.label} archivieren`} disabled={busy} onclick={() => askArchive(f)}>Archivieren</Button>
                        {/if}
                      </span>
                    </FieldOrderItem>
                  {/if}
                {/each}
            {/snippet}
          </FieldOrder>
          {#if !active.length}<p class="muted empty">Noch keine eigenen Felder.</p>{/if}
          <div class="add">
            <Button type="button" onclick={() => openDialog(null)}>Feld hinzufügen</Button>
          </div>

          {#if archived.length}
            <Collapsible class="section">
              <CollapsibleTrigger class="section-trigger">
                Archivierte Felder ({archived.length})<ChevronDownIcon aria-hidden="true" class="icon chevron" />
              </CollapsibleTrigger>
              <CollapsiblePanel>
                <ul class="fields" aria-label="Archivierte Felder">
                  {#each archived as f (f.id)}
                    <li>
                      <span class="main">
                        <span class="label">{f.label}</span>
                        <span class="meta">{TYPE_LABEL[f.fieldType]} · <code>{f.key}</code></span>
                      </span>
                      <span class="row-actions">
                        <Button type="button" class="quiet-button" aria-label={`${f.label} wiederherstellen`} disabled={busy} onclick={() => restore(f)}>Wiederherstellen</Button>
                        <Button type="button" class="quiet-button" aria-label={`${f.label} endgültig löschen…`} disabled={busy} onclick={() => askDelete(f)}>Endgültig löschen…</Button>
                      </span>
                    </li>
                  {/each}
                </ul>
              </CollapsiblePanel>
            </Collapsible>
          {/if}
        {/if}
      </TabsPanel>
    {/each}
  </Tabs>

  <TagSettings />

  <Collapsible class="section history">
    <CollapsibleTrigger class="section-trigger">Verlauf<ChevronDownIcon aria-hidden="true" class="icon chevron" /></CollapsibleTrigger>
    <CollapsiblePanel>
      <RevisionList {revisions} {busy} onundo={undo} />
    </CollapsiblePanel>
  </Collapsible>
</section>

<FieldDialog bind:open={dialogOpen} model={current} field={editing} onsaved={() => { void load(); onchange?.() }} />

<AlertDialog bind:open={askOpen} container={document.body} onOpenChange={onAskChange}>
  <AlertDialogBackdrop />
  <AlertDialogContent>
    <AlertDialogTitle>{ask?.title}</AlertDialogTitle>
    <AlertDialogDescription>{ask?.text}</AlertDialogDescription>
    {#if ask?.details.length}
      <ul class="usage">
        {#each ask.details as d (d)}<li>{d}</li>{/each}
      </ul>
    {/if}
    <div class="dialog-actions">
      <AlertDialogClose>Abbrechen</AlertDialogClose>
      <AlertDialogClose value="confirm" data-variant="solid">{ask?.confirm}</AlertDialogClose>
    </div>
  </AlertDialogContent>
</AlertDialog>

<style>
  .datamodel {
    padding-block: 1rem;
    max-width: 56rem;
  }
  .intro {
    margin: 0 0 1rem;
  }
  .datamodel :global(.models) {
    display: grid;
    grid-template-columns: 11rem minmax(0, 1fr);
    gap: 1.5rem;
    align-items: start;
  }
  .datamodel :global([data-slot="tabs-list"].model-list) {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    border-bottom: none;
    border-inline-end: var(--frame);
  }
  .datamodel :global(.model-list [data-slot="tabs-tab"]) {
    justify-content: flex-start;
  }
  h3.group {
    font-size: 1rem;
    margin: 0 0 0.5rem;
  }
  .fields,
  .datamodel :global(.fields) {
    list-style: none;
    margin: 0 0 1.5rem;
    padding: 0;
    border: var(--frame);
    background: var(--paper);
  }
  .fields li,
  .datamodel :global([data-slot="field-order-item"]) {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    min-height: 2.5rem;
    padding: 0.35rem 0.6rem;
    border-bottom: 1px solid var(--rule-soft);
    background: var(--paper);
  }
  .fields li:last-child,
  .datamodel :global([data-slot="field-order-item"]:last-child) {
    border-bottom: none;
  }
  .system li {
    color: var(--quiet);
    min-height: 2rem;
    padding-block: 0.2rem;
  }
  .locked {
    margin-inline-start: auto;
    font-size: 0.85rem;
  }
  .datamodel :global(.icon) {
    width: 1rem;
    height: 1rem;
    flex: none;
  }
  .handle-space {
    display: inline-block;
  }
  .datamodel :global([data-slot="field-order-handle"]) {
    display: inline-flex;
    cursor: grab;
    color: var(--quiet);
    touch-action: none;
  }
  .datamodel :global([data-slot="field-order-item"]) {
    user-select: none;
  }
  .datamodel :global([data-slot="field-order-item"][data-grabbed]) {
    transform: translate(var(--drag-x, 0), var(--drag-y, 0));
    position: relative;
    z-index: 1;
    box-shadow: 0 8px 20px -10px rgb(20 20 20 / 0.4);
  }
  .main {
    display: grid;
    gap: 0.1rem;
    min-width: 0;
  }
  .label {
    font-weight: 600;
  }
  .meta {
    font-size: 0.85rem;
    color: var(--quiet);
  }
  .note {
    font-size: 0.85rem;
  }
  .badge {
    font-weight: 600;
    color: var(--alert);
  }
  .row-actions {
    display: flex;
    gap: 0.25rem;
    margin-inline-start: auto;
    align-items: center;
  }
  .empty {
    margin: -1rem 0 1rem;
  }
  .add {
    margin-bottom: 1.5rem;
  }
  .datamodel :global(.section) {
    margin-top: 1rem;
  }
  .datamodel :global(.section-trigger) {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    font-weight: 600;
  }
  .datamodel :global(.section-trigger[data-open] .chevron) {
    transform: rotate(180deg);
  }
  .datamodel :global(.section [data-slot="collapsible-panel"]) {
    margin-top: 0.5rem;
  }
  .usage {
    margin: 0.5rem 0 0;
    padding-left: 1.25rem;
  }
</style>
