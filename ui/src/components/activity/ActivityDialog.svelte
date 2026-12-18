<script lang="ts">
  import { CheckIcon, XIcon } from "@lucide/svelte"
  import {
    AlertDialog,
    AlertDialogBackdrop,
    AlertDialogClose,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogTitle,
    AlertDialogTrigger,
  } from "@ui-sdk/svelte/alert-dialog"
  import { Button } from "@ui-sdk/svelte/button"
  import { Checkbox, CheckboxIndicator } from "@ui-sdk/svelte/checkbox"
  import {
    Combobox,
    ComboboxContent,
    ComboboxEmpty,
    ComboboxInput,
    ComboboxItem,
    ComboboxList,
  } from "@ui-sdk/svelte/combobox"
  import { DateInput } from "@ui-sdk/svelte/date-input"
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogTitle } from "@ui-sdk/svelte/dialog"
  import { Field, FieldError, FieldLabel } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/svelte/segmented-control"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { Textarea } from "@ui-sdk/svelte/textarea"
  import { TimeInput } from "@ui-sdk/svelte/time-input"
  import { untrack } from "svelte"
  import {
    DURATIONS,
    linkKey,
    loadLinkTargets,
    REMINDERS,
    selectableTypes,
    useActivities,
    type LinkTargetInfo,
  } from "../../lib/activities.svelte"
  import { toApiError, useApi, type CustomValues } from "../../lib/api/client"
  import type { ActivityLink } from "../../lib/api/generated/ActivityLink"
  import type { CustomField } from "../../lib/api/generated/CustomField"
  import { createErrors } from "../../lib/errors.svelte"
  import { todayIso } from "../../lib/format"
  import { toast } from "../../lib/toast"
  import CustomFieldsSection from "../custom/CustomFieldsSection.svelte"
  import { customErrors } from "../custom/values"
  import { iconFor } from "./icons"

  const api = useApi()
  const center = useActivities()
  const errors = createErrors()
  const NONE = "none"

  let open = $state(false)
  let typeId = $state<string | null>(null)
  let subject = $state("")
  let description = $state("")
  let dueDate = $state<string | null>(todayIso())
  let dueTime = $state<string | null>(null)
  let duration = $state(NONE)
  let reminder = $state(NONE)
  let done = $state(false)
  let links = $state<ActivityLink[]>([])
  let targets = $state<LinkTargetInfo[]>([])
  let adding = $state<string | null>(null)
  let fields = $state<CustomField[] | null>(null)
  let values = $state<CustomValues>({})
  let saving = $state(false)

  const editing = $derived(center.request?.activity ?? null)
  const types = $derived(selectableTypes(center.types, editing?.typeId ?? null))
  const typeName = $derived(center.typeOf(typeId ?? "")?.name ?? "")
  const linked = $derived(links.map((l) => targets.find((t) => t.key === linkKey(l)) ?? { key: linkKey(l), link: l, label: "(gelöscht)", href: "" }))
  const choices = $derived(targets.filter((t) => !links.some((l) => linkKey(l) === t.key)))

  $effect(() => {
    const req = center.request
    untrack(() => {
      if (!req) {
        open = false
        return
      }
      errors.clear()
      const a = req.activity
      const p = req.preset
      const firstType = selectableTypes(center.types)[0]?.id ?? null
      typeId = a?.typeId ?? p.typeId ?? firstType
      subject = a?.subject ?? p.subject ?? ""
      description = a?.description ?? ""
      dueDate = a?.dueDate ?? p.dueDate ?? todayIso()
      dueTime = a?.dueTime ?? p.dueTime ?? null
      duration = a?.durationMinutes != null ? String(a.durationMinutes) : NONE
      reminder = a?.remindOffsetMinutes != null ? String(a.remindOffsetMinutes) : NONE
      done = a ? a.doneAt !== null : false
      links = $state.snapshot(a?.links ?? p.links ?? [])
      values = a ? $state.snapshot(a.custom) : {}
      fields = null
      open = true
      if (!center.types.length) void center.loadTypes().then((t) => (typeId ??= selectableTypes(t)[0]?.id ?? null))
      void api.customFields("activity").then((f) => (fields = f))
      void loadLinkTargets(api).then((t) => (targets = t))
    })
  })

  function close(next: boolean) {
    if (!next) center.closeDialog()
  }

  function addLink(key: string | null) {
    const t = targets.find((x) => x.key === key)
    if (t) links = [...links, t.link]
    adding = null
  }

  const minutes = (list: { value: string; minutes: number | null }[], v: string) => list.find((x) => x.value === v)?.minutes ?? null

  async function save(event: SubmitEvent) {
    event.preventDefault()
    saving = true
    errors.clear()
    const before = editing
    const input = {
      typeId, subject, description, dueDate, dueTime: dueTime ? dueTime.slice(0, 5) : null,
      durationMinutes: minutes(DURATIONS, duration), remindOffsetMinutes: minutes(REMINDERS, reminder),
      done, links: $state.snapshot(links), custom: fields ? $state.snapshot(values) : undefined,
    }
    try {
      const saved = before ? await api.activitiesUpdate(before.id, input) : await api.activitiesCreate(input)
      center.closeDialog()
      center.changed()
      if (saved.doneAt && !before?.doneAt) center.followUp(saved)
      else toast(before ? "Aktivität gespeichert" : "Aktivität geplant")
    } catch (e) {
      errors.take(e)
    } finally {
      saving = false
    }
  }

  async function remove(value: unknown) {
    if (value !== "confirm" || !editing) return
    try {
      await api.activitiesDelete(editing.id)
    } catch (e) {
      toast(toApiError(e).message)
      return
    }
    center.closeDialog()
    center.changed()
    toast("Aktivität gelöscht")
  }
</script>

<Dialog {open} onOpenChange={close}>
  <DialogBackdrop />
  <DialogContent class="form-dialog wide-dialog activity-dialog">
    <DialogTitle>{editing ? "Aktivität bearbeiten" : "Neue Aktivität"}</DialogTitle>
    <form onsubmit={save} class="dialog-form">
      <div class="wide">
        <SegmentedControl aria-label="Typ" bind:value={typeId} class="type-bar">
          <SegmentedControlIndicator />
          {#each types as t (t.id)}
            {@const Icon = iconFor(t.icon)}
            <SegmentedControlItem value={t.id} aria-label={t.name} title={t.name} data-crm-color={t.color}>
              <Icon size={18} aria-hidden="true" />
            </SegmentedControlItem>
          {/each}
        </SegmentedControl>
        {#if errors.for("typeId")}<p class="bad" role="alert">{errors.for("typeId")}</p>{/if}
      </div>
      <Field class="wide" invalid={Boolean(errors.for("subject"))}>
        <FieldLabel>Betreff</FieldLabel>
        <Input bind:value={subject} placeholder={typeName} autocomplete="off" />
        <FieldError>{errors.for("subject")}</FieldError>
      </Field>
      <Field invalid={Boolean(errors.for("dueDate"))}>
        <FieldLabel>Datum</FieldLabel>
        <DateInput locale="de-DE" bind:value={dueDate} />
        <FieldError>{errors.for("dueDate")}</FieldError>
      </Field>
      <Field invalid={Boolean(errors.for("dueTime"))}>
        <FieldLabel>Uhrzeit</FieldLabel>
        <div class="time">
          <TimeInput locale="de-DE" hourCycle={24} bind:value={dueTime} />
          {#if dueTime}<Button type="button" class="quiet-button icon-button" aria-label="Uhrzeit entfernen" onclick={() => (dueTime = null)}><XIcon size={14} aria-hidden="true" /></Button>{/if}
        </div>
        <FieldError>{errors.for("dueTime")}</FieldError>
      </Field>
      <Field>
        <FieldLabel>Dauer</FieldLabel>
        <Select bind:value={duration} items={DURATIONS}>
          <SelectTrigger><SelectValue /></SelectTrigger>
          <SelectContent>
            {#each DURATIONS as d (d.value)}<SelectItem value={d.value}>{d.label}</SelectItem>{/each}
          </SelectContent>
        </Select>
      </Field>
      <Field>
        <FieldLabel>Erinnerung</FieldLabel>
        <Select bind:value={reminder} items={REMINDERS}>
          <SelectTrigger><SelectValue /></SelectTrigger>
          <SelectContent>
            {#each REMINDERS as r (r.value)}<SelectItem value={r.value}>{r.label}</SelectItem>{/each}
          </SelectContent>
        </Select>
      </Field>
      <Field class="wide">
        <FieldLabel>Beschreibung</FieldLabel>
        <Textarea bind:value={description} rows={3} />
      </Field>
      <div class="wide links">
        <span class="label-caps">Verknüpfungen</span>
        <ul aria-label="Verknüpfungen" class="chips">
          {#each linked as l (l.key)}
            <li>
              {#if l.href}<a href={l.href} onclick={() => center.closeDialog()}>{l.label}</a>{:else}{l.label}{/if}
              <Button type="button" class="quiet-button icon-button" aria-label={`${l.label} entfernen`} onclick={() => (links = links.filter((x) => linkKey(x) !== l.key))}>
                <XIcon size={12} aria-hidden="true" />
              </Button>
            </li>
          {/each}
        </ul>
        <Combobox value={adding} onValueChange={(v) => addLink(v as string | null)} items={choices.map((c) => ({ value: c.key, label: c.label }))}>
          <ComboboxInput aria-label="Verknüpfung hinzufügen" placeholder="Firma, Kontakt oder Projekt…" />
          <ComboboxContent>
            <ComboboxEmpty>Nichts gefunden.</ComboboxEmpty>
            <ComboboxList>
              {#each choices as c (c.key)}<ComboboxItem value={c.key} label={c.label}>{c.label}</ComboboxItem>{/each}
            </ComboboxList>
          </ComboboxContent>
        </Combobox>
        {#if errors.for("links")}<p class="bad" role="alert">{errors.for("links")}</p>{/if}
      </div>
      {#if fields}
        <CustomFieldsSection model="activity" {fields} bind:values readonly={false} errors={customErrors(errors.all)} existing={editing !== null} class="wide" />
      {/if}
      <Field class="wide done">
        <Checkbox bind:checked={done}><CheckboxIndicator><CheckIcon size={12} aria-hidden="true" /></CheckboxIndicator></Checkbox>
        <FieldLabel>Erledigt</FieldLabel>
      </Field>
      <div class="dialog-actions wide">
        {#if editing}
          <AlertDialog container={document.body} onOpenChange={(o, details) => { if (!o) void remove(details.returnValue) }}>
            <AlertDialogTrigger class="quiet-button delete">Löschen</AlertDialogTrigger>
            <AlertDialogBackdrop />
            <AlertDialogContent>
              <AlertDialogTitle>Aktivität löschen?</AlertDialogTitle>
              <AlertDialogDescription>„{editing.subject}“ verschwindet aus Listen und Verlauf.</AlertDialogDescription>
              <div class="dialog-actions">
                <AlertDialogClose>Abbrechen</AlertDialogClose>
                <AlertDialogClose value="confirm" data-agent-confirm="Löscht die Aktivität">Endgültig löschen</AlertDialogClose>
              </div>
            </AlertDialogContent>
          </AlertDialog>
        {/if}
        <DialogClose type="button">Abbrechen</DialogClose>
        <Button type="submit" data-variant="solid" disabled={saving}>Speichern</Button>
      </div>
    </form>
  </DialogContent>
</Dialog>

<style>
  :global(.activity-dialog .type-bar) {
    display: inline-flex;
  }
  :global(.activity-dialog .type-bar [data-slot="segmented-control-item"]) {
    color: var(--crm-color, var(--ink));
    padding-inline: 0.7rem;
  }
  :global(.activity-dialog .type-bar [data-slot="segmented-control-item"][data-checked]) {
    color: var(--paper);
  }
  .time {
    display: flex;
    align-items: center;
    gap: 0.35rem;
  }
  .links {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .chips li {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    padding: 0.1rem 0.25rem 0.1rem 0.6rem;
    border: 1px solid var(--rule-soft);
    border-radius: 999px;
    font-size: 0.875rem;
  }
  :global(.activity-dialog .done) {
    flex-direction: row;
    align-items: center;
    gap: 0.5rem;
  }
  :global(.activity-dialog .delete) {
    margin-inline-end: auto;
    color: var(--alert);
  }
  .bad {
    color: var(--alert);
    margin: 0.35rem 0 0;
    font-size: 0.85rem;
  }
</style>
