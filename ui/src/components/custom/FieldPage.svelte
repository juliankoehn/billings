<script lang="ts">
  import {
    AlertDialog,
    AlertDialogBackdrop,
    AlertDialogClose,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogTitle,
  } from "@ui-sdk/svelte/alert-dialog"
  import { Button } from "@ui-sdk/svelte/button"
  import { Checkbox, CheckboxIndicator } from "@ui-sdk/svelte/checkbox"
  import { Field, FieldError, FieldLabel } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { Switch, SwitchThumb } from "@ui-sdk/svelte/switch"
  import { CheckIcon, ChevronLeftIcon } from "@lucide/svelte"
  import { onDestroy, untrack } from "svelte"
  import { toApiError, useApi } from "../../lib/api/client"
  import type { CustomField } from "../../lib/api/generated/CustomField"
  import type { CustomModel } from "../../lib/api/generated/CustomModel"
  import type { FieldType } from "../../lib/api/generated/FieldType"
  import type { TypeChangePreview } from "../../lib/api/generated/TypeChangePreview"
  import { useRouter } from "../../lib/router.svelte"
  import { toast } from "../../lib/toast"
  import TextField from "../TextField.svelte"
  import FieldConfirm from "./FieldConfirm.svelte"
  import { LINK_TARGETS, TYPE_LABEL, TYPES, modelLabel, suggestKey } from "./labels"
  import { claimPageFocus, returnToRow } from "./page-focus"

  interface Props {
    model: CustomModel
    /** `null`: neues Feld anlegen. */
    fieldId: string | null
    onchange?: () => void
  }

  type OptionDraft = { uid: number; id: string; label: string; hidden: boolean }

  const { model, fieldId, onchange }: Props = $props()
  const api = useApi()
  const router = useRouter()
  const back = $derived(`#/settings/datamodel/${model}`)
  let field = $state<CustomField | null>(null)
  let loaded = $state(false)
  let loadError = $state<string | null>(null)
  let root = $state<HTMLElement>()
  let confirm = $state<FieldConfirm>()
  const SHOWN_FAILURES = 10

  let label = $state("")
  let key = $state("")
  let keyTouched = $state(false)
  let fieldType = $state<FieldType>("text")
  let required = $state(false)
  let showOnDocuments = $state(false)
  let linkModel = $state<CustomModel | null>(null)
  let options = $state<OptionDraft[]>([])
  let issues = $state<Record<string, string>>({})
  let general = $state<string | null>(null)
  let saving = $state(false)

  let retyping = $state(false)
  let retypeTo = $state<FieldType | null>(null)
  let preview = $state<TypeChangePreview | null>(null)
  let previewError = $state<string | null>(null)
  let nextUid = 0

  const currentType = $derived(field ? field.fieldType : fieldType)
  const isSelect = $derived(currentType === "select" || currentType === "multiSelect")
  const retypeChoices = $derived(TYPES.filter((t) => t !== field?.fieldType))

  $effect(() => {
    if (!fieldId) {
      untrack(reset)
      loaded = true
      void claimPageFocus(root)
      return
    }
    api
      .customFields(model)
      .then((list) => {
        field = list.find((f) => f.id === fieldId) ?? null
        reset()
      })
      .catch((e) => (loadError = toApiError(e).message))
      .finally(() => {
        loaded = true
        void claimPageFocus(root)
      })
  })

  const editable = $derived(!field || field.status === "active")

  // Ungespeicherte Eingaben: vor dem Verlassen über Navigation, Zurück-Link oder Browser-Zurück
  // nachfragen. Abbrechen und Speichern verlassen die Seite ohne Rückfrage.
  const snapshot = () =>
    JSON.stringify({
      label, key: keyTouched ? key : null, fieldType, required, showOnDocuments, linkModel,
      options: options.map(({ label, hidden }) => ({ label, hidden })),
    })
  let initial = $state("")
  const dirty = $derived(loaded && editable && snapshot() !== initial)
  let leaving = false
  let leaveOpen = $state(false)
  let pendingLeave: (() => void) | null = null

  $effect(() =>
    router.block((proceed) => {
      if (leaving || !dirty) return true
      pendingLeave = proceed
      leaveOpen = true
      return false
    }),
  )

  function onLeaveAnswer(next: boolean, details: { returnValue?: string }) {
    if (next) return
    const proceed = pendingLeave
    pendingLeave = null
    if (details.returnValue === "discard" && proceed) {
      leaving = true
      proceed()
    }
  }

  let savedId: string | null = null
  onDestroy(() => returnToRow(savedId ?? fieldId))

  function leave() {
    leaving = true
    router.navigate(back)
  }

  function done(id: string | null = field?.id ?? null) {
    savedId = id
    leaving = true
    onchange?.()
    router.redirect(back)
  }

  $effect(() => {
    if (!keyTouched) key = suggestKey(label)
  })

  $effect(() => {
    const to = retypeTo
    if (!field || !to) return
    const id = field.id
    preview = null
    previewError = null
    api
      .customFieldTypePreview(id, to)
      .then((p) => {
        if (retypeTo === to) preview = p
      })
      .catch((e) => {
        if (retypeTo === to) previewError = toApiError(e).message
      })
  })

  function reset() {
    issues = {}
    general = null
    saving = false
    retyping = false
    retypeTo = null
    preview = null
    previewError = null
    label = field?.label ?? ""
    key = field?.key ?? ""
    keyTouched = !!field
    fieldType = field?.fieldType ?? "text"
    required = field?.required ?? false
    showOnDocuments = field?.showOnDocuments ?? false
    linkModel = field?.linkModel ?? null
    options = (field?.options ?? []).map((o) => ({ ...o, uid: nextUid++ }))
    initial = snapshot()
  }

  function addOption() {
    options.push({ uid: nextUid++, id: "", label: "", hidden: false })
  }

  function take(e: unknown) {
    const err = toApiError(e)
    const shown = new Set(["label", "key", "options", "linkModel"])
    issues = Object.fromEntries(err.issues.map((i) => [i.field, i.message]))
    const rest = err.issues.filter((i) => !shown.has(i.field)).map((i) => i.message)
    general = err.issues.length ? (rest.length ? rest.join(" ") : null) : err.message
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault()
    saving = true
    issues = {}
    general = null
    const opts = isSelect ? options.map(({ id, label, hidden }) => ({ id, label, hidden })) : []
    try {
      if (field) {
        await api.customFieldUpdate(field.id, {
          label, key: key.trim(), required, options: opts, showOnDocuments,
        })
        toast(`Feld „${label.trim()}“ gespeichert`)
      } else {
        const created = await api.customFieldCreate(model, {
          label,
          key: keyTouched ? key.trim() || null : null,
          fieldType,
          required,
          options: opts,
          linkModel: fieldType === "link" ? linkModel : null,
          showOnDocuments: model === "article" || model === "activity" ? false : showOnDocuments,
        })
        toast(`Feld „${created.label}“ angelegt`)
        done(created.id)
        return
      }
      done()
    } catch (e) {
      take(e)
    } finally {
      saving = false
    }
  }

  async function changeType() {
    if (!field || !retypeTo) return
    saving = true
    try {
      const changed = await api.customFieldChangeType(field.id, retypeTo)
      toast(`Typ von „${changed.label}“ geändert`, { description: "Vorher wurde eine Sicherung angelegt." })
      done()
    } catch (e) {
      previewError = toApiError(e).message
    } finally {
      saving = false
    }
  }

  const plural = (n: number) => (n === 1 ? "1 Wert lässt" : `${n} Werte lassen`)
</script>

<div class="dm-page field-page" bind:this={root}>
  <a class="back" href={back}><ChevronLeftIcon aria-hidden="true" class="icon" />{modelLabel(model)}</a>
  {#if !loaded}
    <p class="muted">Lädt …</p>
  {:else if loadError}
    <h2 class="section-title" tabindex="-1">Feld bearbeiten</h2>
    <p class="bad" role="alert">Das Feld ließ sich nicht laden.</p>
    <p class="muted">{loadError}</p>
  {:else if fieldId && !field}
    <h2 class="section-title" tabindex="-1">Feld bearbeiten</h2>
    <p class="muted">Dieses Feld gibt es nicht mehr.</p>
  {:else if !editable}
    <h2 class="section-title" tabindex="-1">{field?.label}</h2>
    <p class="muted">Dieses Feld lässt sich hier nicht bearbeiten.</p>
  {:else}
    <h2 class="section-title" id="field-heading" tabindex="-1">{field ? "Feld bearbeiten" : "Feld hinzufügen"}</h2>
    <p class="muted lead">Eigenes Feld am Modell {modelLabel(model)}.</p>
    <form onsubmit={submit} class="dialog-form" aria-labelledby="field-heading">
      {#if general}<p class="bad wide" role="alert">{general}</p>{/if}
      <TextField label="Beschriftung" bind:value={label} error={issues.label} />
      <TextField
        label="Schlüssel"
        bind:value={key}
        error={issues.key}
        description="Für Platzhalter wie {'{kunde.schluessel}'}"
        onchange={() => (keyTouched = true)}
      />

      {#if field}
        <div class="type-row wide">
          <span class="type-label">Typ</span>
          <span>{TYPE_LABEL[field.fieldType]}</span>
          {#if !retyping}
            <Button type="button" class="quiet-button" onclick={() => (retyping = true)}>Typ ändern…</Button>
          {/if}
        </div>
        {#if field.fieldType === "link" && field.linkModel}
          <p class="muted wide">Verknüpft mit {modelLabel(field.linkModel)}</p>
        {/if}
      {:else}
        <Field>
          <FieldLabel>Typ</FieldLabel>
          <Select bind:value={fieldType} items={TYPES.map((t) => ({ value: t, label: TYPE_LABEL[t] }))}>
            <SelectTrigger><SelectValue /></SelectTrigger>
            <SelectContent>
              {#each TYPES as t (t)}<SelectItem value={t}>{TYPE_LABEL[t]}</SelectItem>{/each}
            </SelectContent>
          </Select>
        </Field>
        {#if fieldType === "link"}
          <Field invalid={issues.linkModel ? true : undefined}>
            <FieldLabel>Verknüpft mit</FieldLabel>
            <Select bind:value={linkModel} items={LINK_TARGETS}>
              <SelectTrigger><SelectValue placeholder="Modell wählen" /></SelectTrigger>
              <SelectContent>
                {#each LINK_TARGETS as m (m.value)}<SelectItem value={m.value}>{m.label}</SelectItem>{/each}
              </SelectContent>
            </Select>
            {#if issues.linkModel}<FieldError match>{issues.linkModel}</FieldError>{/if}
          </Field>
        {/if}
      {/if}

      {#if retyping && field}
        <section class="retype wide" aria-label="Typ ändern">
          <Field>
            <FieldLabel>Neuer Typ</FieldLabel>
            <Select bind:value={retypeTo} items={retypeChoices.map((t) => ({ value: t, label: TYPE_LABEL[t] }))}>
              <SelectTrigger><SelectValue placeholder="Typ wählen" /></SelectTrigger>
              <SelectContent>
                {#each retypeChoices as t (t)}<SelectItem value={t}>{TYPE_LABEL[t]}</SelectItem>{/each}
              </SelectContent>
            </Select>
          </Field>
          {#if previewError}
            <p class="bad" role="alert">{previewError}</p>
          {:else if preview}
            {#if preview.failures.length}
              <p>
                {plural(preview.failures.length)} sich nicht umwandeln: {preview.failures
                  .slice(0, SHOWN_FAILURES)
                  .map((f) => f.value)
                  .join(", ")}{preview.failures.length > SHOWN_FAILURES ? ", …" : ""}
              </p>
              <p class="muted">Diese Werte werden beim Ändern geleert.</p>
            {:else}
              <p>{preview.total ? `Alle ${preview.total} Werte lassen sich umwandeln.` : "Das Feld hat noch keine Werte."}</p>
            {/if}
          {/if}
          <p class="muted">Vorher wird eine Sicherung angelegt. Eine Typänderung lässt sich nicht zurücknehmen.</p>
          <div class="row">
            <Button type="button" class="quiet-button" onclick={() => { retyping = false; retypeTo = null }}>Abbrechen</Button>
            <Button type="button" data-variant="solid" disabled={saving || !preview || !!previewError} onclick={changeType}>Typ ändern</Button>
          </div>
        </section>
      {/if}


      {#if isSelect}
        <fieldset class="options wide">
          <legend>Optionen</legend>
          <ul>
            {#each options as o, i (o.uid)}
              <li>
                <Input bind:value={o.label} aria-label={`Option ${i + 1}`} autocomplete="off" />
                <label class="check-row">
                  <Checkbox bind:checked={o.hidden}><CheckboxIndicator><CheckIcon aria-hidden="true" /></CheckboxIndicator></Checkbox>
                  Ausgeblendet
                </label>
                <Button type="button" class="quiet-button" aria-label={`Option ${i + 1} entfernen`} onclick={() => options.splice(i, 1)}>Entfernen</Button>
              </li>
            {/each}
          </ul>
          <Button type="button" onclick={addOption}>Option hinzufügen</Button>
          {#if issues.options}<p class="bad" role="alert">{issues.options}</p>{/if}
        </fieldset>
      {/if}

      <Field class="wide">
        <label class="switch-row"><Switch bind:checked={required}><SwitchThumb /></Switch>Pflichtfeld</label>
      </Field>
      {#if model !== "article" && model !== "activity"}
        <Field class="wide">
          <label class="switch-row"><Switch bind:checked={showOnDocuments}><SwitchThumb /></Switch>Auf Dokumenten zeigen</label>
        </Field>
      {/if}

      <div class="form-actions wide">
        {#if field}
          <Button type="button" class="quiet-button archive" disabled={saving} onclick={() => field && confirm?.archive(field)}>Archivieren…</Button>
        {/if}
        <Button type="button" onclick={leave}>Abbrechen</Button>
        <Button type="submit" data-variant="solid" disabled={saving}>{field ? "Speichern" : "Feld anlegen"}</Button>
      </div>
    </form>
  {/if}
</div>

<FieldConfirm bind:this={confirm} onbusy={(b) => (saving = b)} ondone={(ok) => { if (ok) done() }} />

<AlertDialog bind:open={leaveOpen} container={document.body} onOpenChange={onLeaveAnswer}>
  <AlertDialogBackdrop />
  <AlertDialogContent>
    <AlertDialogTitle>Änderungen verwerfen?</AlertDialogTitle>
    <AlertDialogDescription>Das Feld hat ungespeicherte Änderungen. Sie gehen beim Verlassen der Seite verloren.</AlertDialogDescription>
    <div class="dialog-actions">
      <AlertDialogClose>Weiter bearbeiten</AlertDialogClose>
      <AlertDialogClose value="discard" data-variant="solid">Verwerfen</AlertDialogClose>
    </div>
  </AlertDialogContent>
</AlertDialog>

<style>
  .field-page {
    max-width: 44rem;
  }
  .lead {
    margin: -0.5rem 0 1rem;
  }
  .form-actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    margin-top: 0.5rem;
  }
  .form-actions :global(.archive) {
    margin-inline-end: auto;
  }
  .switch-row,
  .check-row {
    display: flex;
    align-items: center;
    gap: 0.6rem;
  }
  .type-row {
    display: flex;
    align-items: center;
    gap: 0.75rem;
  }
  .type-label {
    font-weight: 600;
  }
  .retype {
    display: grid;
    gap: 0.6rem;
    padding: 0.75rem 1rem;
    border: var(--frame);
  }
  .retype p {
    margin: 0;
  }
  .row {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
  }
  .options {
    border: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 0.5rem;
    justify-items: start;
  }
  .options legend {
    font-weight: 600;
    padding: 0;
    margin-bottom: 0.5rem;
  }
  .options ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 0.4rem;
    width: 100%;
  }
  .options li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 0.75rem;
  }
  .bad {
    color: var(--alert);
    margin: 0;
  }
  p.muted {
    margin: 0;
  }
</style>
