<script lang="ts">
  import { ArrowDown, ArrowUp, X } from "@lucide/svelte"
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
  import { Field } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import { tick } from "svelte"
  import { toApiError, useApi } from "../../lib/api/client"
  import type { Customer } from "../../lib/api/generated/Customer"
  import type { Project } from "../../lib/api/generated/Project"
  import type { ProjectContactInput } from "../../lib/api/generated/ProjectContactInput"
  import { nameOf } from "../../lib/people"
  import { toInput } from "../../lib/projects"

  interface Props {
    project: Project
    onchanged: (project: Project) => void
  }

  const { project, onchanged }: Props = $props()
  const api = useApi()
  let recipient = $state<Customer | null>(null)
  let people = $state<Customer[]>([])
  let query = $state("")
  let error = $state("")

  $effect(() => {
    const customerId = project.customerId
    void api.customersGet(customerId).then(async (c) => {
      recipient = c
      people = c.kind === "company" ? await api.customersContactsOf(c.id) : []
    })
  })

  const byId = $derived(new Map(people.map((p) => [p.id, p])))
  const contacts = $derived([...project.contacts].sort((a, b) => a.position - b.position))
  const choices = $derived(
    people
      .filter((p) => !project.contacts.some((c) => c.personId === p.id))
      .map((p) => ({ value: p.id, label: nameOf(p) }))
      .sort((a, b) => a.label.localeCompare(b.label, "de")),
  )
  const label = (personId: string) => {
    const p = byId.get(personId)
    return p ? nameOf(p) : "Unbekannter Kontakt"
  }

  let queue = Promise.resolve()

  /** Änderungen nacheinander, jede auf dem Stand der vorigen (Rolle per Blur, dann Verschieben). */
  function update(change: (list: ProjectContactInput[]) => ProjectContactInput[]) {
    queue = queue.then(async () => {
      error = ""
      const list = contacts.map((c) => ({ personId: c.personId, role: c.role }))
      try {
        onchanged(await api.projectsUpdate(project.id, { ...toInput(project), contacts: change(list) }))
      } catch (e) {
        error = toApiError(e).message
      }
    })
    return queue
  }

  async function add(value: unknown) {
    if (!value) return
    await update((list) => [...list, { personId: String(value), role: "" }])
    await tick()
    query = ""
  }

  function move(personId: string, by: -1 | 1) {
    void update((list) => {
      const index = list.findIndex((c) => c.personId === personId)
      const [item] = list.splice(index, 1)
      list.splice(index + by, 0, item)
      return list
    })
  }

  function setRole(personId: string, role: string) {
    if (contacts.find((c) => c.personId === personId)?.role === role.trim()) return
    void update((list) => list.map((c) => (c.personId === personId ? { ...c, role: role.trim() } : c)))
  }
</script>

<section class="project-contacts" aria-labelledby="project-contacts-title">
  <h2 id="project-contacts-title" class="section">Ansprechpersonen</h2>
  {#if recipient?.kind === "person"}
    <p class="muted">Ansprechpersonen gibt es nur bei Firmen als Empfänger.</p>
  {:else if recipient}
    {#if contacts.length}
      <ol class="crm-rows" aria-label="Ansprechpersonen">
        {#each contacts as c, i (c.personId)}
          <li>
            <a class="crm-label" href={`#/contacts/${c.personId}`}>{label(c.personId)}</a>
            <Input
              class="role"
              value={c.role}
              aria-label={`Rolle von ${label(c.personId)}`}
              placeholder="Rolle, z. B. Technik"
              autocomplete="off"
              onkeydown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault()
                  setRole(c.personId, e.currentTarget.value)
                }
              }}
              onblur={(e) => setRole(c.personId, e.currentTarget.value)}
            />
            <span class="row-actions">
              <Button class="quiet-button" aria-label={`${label(c.personId)} nach oben`} disabled={i === 0} onclick={() => move(c.personId, -1)}>
                <ArrowUp size={14} aria-hidden="true" />
              </Button>
              <Button class="quiet-button" aria-label={`${label(c.personId)} nach unten`} disabled={i === contacts.length - 1} onclick={() => move(c.personId, 1)}>
                <ArrowDown size={14} aria-hidden="true" />
              </Button>
              <Button class="quiet-button" aria-label={`${label(c.personId)} entfernen`} onclick={() => update((list) => list.filter((x) => x.personId !== c.personId))}>
                <X size={14} aria-hidden="true" />
              </Button>
            </span>
          </li>
        {/each}
      </ol>
      <p class="hint muted">Die erste Person wird Ansprechpartner von Rechnungen aus diesem Projekt.</p>
    {:else}
      <p class="muted">Noch keine Ansprechpersonen.</p>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <Field class="add">
      <Combobox value={null} onValueChange={add} bind:query items={choices} autoHighlight>
        <ComboboxLabel>Ansprechperson hinzufügen</ComboboxLabel>
        <ComboboxInput placeholder={people.length ? "Kontakt der Firma suchen…" : "Die Firma hat noch keine Kontakte"} />
        <ComboboxContent>
          <ComboboxEmpty>Kein weiterer Kontakt dieser Firma.</ComboboxEmpty>
          <ComboboxList>
            {#each choices as c (c.value)}<ComboboxItem value={c.value} label={c.label}>{c.label}</ComboboxItem>{/each}
          </ComboboxList>
        </ComboboxContent>
      </Combobox>
    </Field>
  {/if}
</section>

<style>
  .project-contacts {
    margin: 0 0 2.5rem;
    max-width: 48rem;
  }
  .section {
    font-size: 1.15rem;
    margin: 0 0 0.75rem;
  }
  .project-contacts :global(.role) {
    flex: 0 1 14rem;
  }
  .hint {
    margin: -0.25rem 0 0.75rem;
    font-size: 0.85rem;
  }
  .error {
    color: var(--alert);
  }
  .project-contacts :global(.add) {
    max-width: 24rem;
  }
</style>
