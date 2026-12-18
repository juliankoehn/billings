<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { Field, FieldError, FieldLabel } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import { Textarea } from "@ui-sdk/svelte/textarea"
  import { toApiError, useApi } from "../../lib/api/client"
  import type { Note } from "../../lib/api/generated/Note"
  import type { NoteLink } from "../../lib/api/generated/NoteLink"
  import { toLocalInput } from "../../lib/crm"

  interface Props {
    links: NoteLink[]
    onsaved: (note: Note) => void
  }

  const { links, onsaved }: Props = $props()
  const api = useApi()
  let title = $state("")
  let body = $state("")
  let date = $state(toLocalInput(new Date()))
  let dateTouched = $state(false)
  let error = $state<string | null>(null)
  let saving = $state(false)

  async function save(e: SubmitEvent) {
    e.preventDefault()
    error = null
    saving = true
    try {
      const notedAt = dateTouched && date ? new Date(date).toISOString() : null
      const note = await api.notesCreate({ title, body, notedAt, links })
      title = ""
      body = ""
      date = toLocalInput(new Date())
      dateTouched = false
      onsaved(note)
    } catch (err) {
      error = toApiError(err).message
    } finally {
      saving = false
    }
  }
</script>

<form class="composer" onsubmit={save} aria-label="Neue Notiz">
  <Field>
    <FieldLabel>Titel (optional)</FieldLabel>
    <Input bind:value={title} autocomplete="off" />
  </Field>
  <Field invalid={error ? true : undefined}>
    <FieldLabel>Notiz</FieldLabel>
    <Textarea bind:value={body} rows={3} placeholder="Was ist passiert?" />
    {#if error}<FieldError match>{error}</FieldError>{/if}
  </Field>
  <div class="row">
    <Field class="date">
      <FieldLabel>Datum</FieldLabel>
      <Input type="datetime-local" bind:value={date} oninput={() => (dateTouched = true)} />
    </Field>
    <Button type="submit" data-variant="solid" disabled={saving || (!title.trim() && !body.trim())}>Notiz speichern</Button>
  </div>
</form>

<style>
  .composer {
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
    padding: 0.9rem;
    border: var(--frame);
    background: var(--paper);
    margin-bottom: 1rem;
  }
  .row {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
  }
</style>
