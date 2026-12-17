<script lang="ts">
  import { XIcon } from "@lucide/svelte"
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
  import {
    Combobox,
    ComboboxContent,
    ComboboxEmpty,
    ComboboxInput,
    ComboboxItem,
    ComboboxLabel,
    ComboboxList,
  } from "@ui-sdk/svelte/combobox"
  import { Field, FieldLabel } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import { onMount, tick } from "svelte"
  import CustomFieldsSection from "../components/custom/CustomFieldsSection.svelte"
  import { customErrors } from "../components/custom/values"
  import TextField from "../components/TextField.svelte"
  import { toApiError, useApi, type CustomValues } from "../lib/api/client"
  import type { CustomField } from "../lib/api/generated/CustomField"
  import type { Note } from "../lib/api/generated/Note"
  import type { NoteLink } from "../lib/api/generated/NoteLink"
  import { toLocalInput } from "../lib/crm"
  import { describeLink, linkKey, noteLabel, noteTargets, type LinkInfo } from "../lib/notes"
  import { useRouter } from "../lib/router.svelte"
  import { toast } from "../lib/toast"

  interface Props {
    /** `null`: neue Notiz. */
    id: string | null
  }

  const { id }: Props = $props()
  const api = useApi()
  const router = useRouter()
  let note = $state<Note | null>(null)
  let title = $state("")
  let body = $state("")
  let date = $state(toLocalInput(new Date()))
  let dateTouched = $state(false)
  let links = $state<NoteLink[]>([])
  let fields = $state<CustomField[]>([])
  let values = $state<CustomValues>({})
  let targets = $state<Map<string, LinkInfo>>(new Map())
  let query = $state("")
  let issues = $state<{ field: string; message: string }[]>([])
  let error = $state<string | null>(null)
  let saving = $state(false)
  let loaded = $state(false)

  const linked = $derived(links.map((l) => describeLink(targets, l)))
  const choices = $derived(
    [...targets.values()]
      .filter((t) => !links.some((l) => linkKey(l) === t.key))
      .map((t) => ({ value: t.key, label: `${t.name} (${t.kind})` })),
  )
  const issue = (field: string) => issues.find((i) => i.field === field)?.message

  onMount(async () => {
    const [f, t, n] = await Promise.all([api.customFields("note"), noteTargets(api), id ? api.notesGet(id) : Promise.resolve(null)])
    fields = f
    targets = t
    if (n) {
      note = n
      title = n.title
      body = n.body
      date = toLocalInput(new Date(n.notedAt))
      links = n.links
      values = { ...n.custom }
    }
    loaded = true
  })

  async function addLink(key: unknown) {
    const target = targets.get(String(key))
    if (target && !links.some((l) => linkKey(l) === target.key)) links = [...links, target.link]
    await tick()
    query = ""
  }

  async function save(e: SubmitEvent) {
    e.preventDefault()
    saving = true
    error = null
    issues = []
    try {
      const notedAt = dateTouched && date ? new Date(date).toISOString() : null
      const input = { title, body, notedAt, links, custom: values }
      if (note) {
        note = await api.notesUpdate(note.id, input)
        dateTouched = false
        toast("Notiz gespeichert")
      } else {
        const created = await api.notesCreate(input)
        router.navigate(`#/notes/${created.id}`)
      }
    } catch (err) {
      const apiError = toApiError(err)
      error = apiError.message
      issues = apiError.issues
    } finally {
      saving = false
    }
  }

  async function remove(open: boolean, returnValue: unknown) {
    if (open || returnValue !== "confirm" || !note) return
    await api.notesDelete(note.id)
    router.navigate("#/notes")
  }
</script>

<nav class="crumbs" aria-label="Pfad"><a href="#/notes">Notizen</a> / <span>{note ? noteLabel(note) : "Neue Notiz"}</span></nav>

{#if loaded}
  <form class="note-form" onsubmit={save} aria-label={note ? "Notiz bearbeiten" : "Neue Notiz"}>
    <header class="page-header">
      <h1>{note ? noteLabel(note) : "Neue Notiz"}</h1>
      <div class="actions">
        {#if note}
          <AlertDialog container={document.body} onOpenChange={(open, d) => remove(open, d.returnValue)}>
            <AlertDialogTrigger>Löschen</AlertDialogTrigger>
            <AlertDialogBackdrop />
            <AlertDialogContent>
              <AlertDialogTitle>Notiz löschen?</AlertDialogTitle>
              <AlertDialogDescription>Die Notiz verschwindet aus der Liste und den Zeitleisten.</AlertDialogDescription>
              <div class="dialog-actions">
                <AlertDialogClose>Abbrechen</AlertDialogClose>
                <AlertDialogClose value="confirm" data-variant="solid" data-agent-confirm="Löscht die Notiz">Notiz löschen</AlertDialogClose>
              </div>
            </AlertDialogContent>
          </AlertDialog>
        {/if}
        <Button type="submit" data-variant="solid" disabled={saving}>Speichern</Button>
      </div>
    </header>

    {#if error && !issues.length}<p class="error" role="alert">{error}</p>{/if}

    <div class="grid">
      <div class="main">
        <TextField label="Titel" bind:value={title} error={issue("title")} />
        <TextField label="Text" bind:value={body} multiline description="Klartext; Leerzeilen trennen Absätze." />
        <Field class="date">
          <FieldLabel>Datum</FieldLabel>
          <Input type="datetime-local" bind:value={date} oninput={() => (dateTouched = true)} />
        </Field>
        <CustomFieldsSection model="note" {fields} bind:values readonly={false} errors={customErrors(issues)} existing={note !== null} />
      </div>

      <section class="links" aria-labelledby="links-title">
        <h2 id="links-title">Verknüpfungen</h2>
        <ul class="link-list" aria-label="Verknüpfungen">
          {#each linked as l (l.key)}
            <li>
              <span class="kind">{l.kind}</span>
              {#if l.href}<a href={l.href}>{l.name}</a>{:else}<span>{l.name}</span>{/if}
              <button type="button" class="remove" aria-label={`Verknüpfung ${l.name} entfernen`} onclick={() => (links = links.filter((x) => linkKey(x) !== l.key))}>
                <XIcon size={14} aria-hidden="true" />
              </button>
            </li>
          {:else}
            <li class="none">Lose Notiz, mit nichts verknüpft.</li>
          {/each}
        </ul>
        {#if issue("links")}<p class="error" role="alert">{issue("links")}</p>{/if}
        <Field>
          <Combobox value={null} onValueChange={addLink} bind:query items={choices} autoHighlight>
            <ComboboxLabel>Verknüpfung hinzufügen</ComboboxLabel>
            <ComboboxInput placeholder="Firma, Kontakt oder Projekt suchen…" />
            <ComboboxContent>
              <ComboboxEmpty>Nichts gefunden.</ComboboxEmpty>
              <ComboboxList>
                {#each choices as c (c.value)}<ComboboxItem value={c.value} label={c.label}>{c.label}</ComboboxItem>{/each}
              </ComboboxList>
            </ComboboxContent>
          </Combobox>
        </Field>
      </section>
    </div>
  </form>
{/if}

<style>
  .crumbs {
    font-size: 0.85rem;
    color: var(--quiet);
    margin-bottom: 0.6rem;
  }
  .crumbs a {
    color: var(--quiet);
  }
  .actions {
    display: flex;
    gap: 0.5rem;
  }
  .grid {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(0, 1fr);
    gap: 2.5rem;
    align-items: start;
  }
  @media (max-width: 900px) {
    .grid {
      grid-template-columns: 1fr;
    }
  }
  .main {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }
  .main :global(.date) {
    max-width: 16rem;
  }
  .main :global(textarea) {
    min-height: 12rem;
  }
  .links {
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }
  .links h2 {
    font-size: 1rem;
    margin: 0;
  }
  .link-list {
    margin: 0;
    padding: 0;
    list-style: none;
    border: var(--frame);
    background: var(--paper);
  }
  .link-list li {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    min-height: 2.4rem;
    padding: 0.3rem 0.6rem;
    border-bottom: 1px solid var(--rule-soft);
  }
  .link-list li:last-child {
    border-bottom: none;
  }
  .kind {
    font-size: 0.75rem;
    color: var(--quiet);
    min-width: 3.5rem;
  }
  .none {
    color: var(--quiet);
  }
  .remove {
    display: inline-grid;
    place-items: center;
    margin-inline-start: auto;
    width: 1.6rem;
    height: 1.6rem;
    padding: 0;
    border: none;
    background: transparent;
    color: var(--quiet);
    cursor: pointer;
  }
  .remove:hover {
    color: var(--ink);
    background: var(--rule-soft);
  }
  .error {
    color: var(--alert);
  }
</style>
