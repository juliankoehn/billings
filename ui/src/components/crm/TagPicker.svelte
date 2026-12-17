<script lang="ts">
  import { XIcon } from "@lucide/svelte"
  import { Input } from "@ui-sdk/svelte/input"
  import { Popover, PopoverContent, PopoverTitle, PopoverTrigger } from "@ui-sdk/svelte/popover"
  import type { Tag } from "../../lib/api/generated/Tag"
  import { CRM_COLORS } from "../custom/labels"

  interface Props {
    tags: Tag[]
    value: string[]
    onchange: (tagIds: string[]) => Promise<void> | void
    oncreate: (label: string, color: Tag["color"]) => Promise<Tag>
  }

  const { tags, value, onchange, oncreate }: Props = $props()
  let open = $state(false)
  let query = $state("")
  let busy = $state(false)

  const fold = (s: string) => s.trim().toLocaleLowerCase("de")
  const assigned = $derived(value.map((id) => tags.find((t) => t.id === id)).filter((t): t is Tag => t !== undefined))
  const choices = $derived(
    tags.filter((t) => !t.archived && !value.includes(t.id) && (!query.trim() || fold(t.label).includes(fold(query)))),
  )
  const canCreate = $derived(query.trim() !== "" && !tags.some((t) => fold(t.label) === fold(query)))

  async function add(id: string) {
    busy = true
    try {
      await onchange([...value, id])
      open = false
      query = ""
    } catch {
      // Die Meldung zeigt der Aufrufer.
    } finally {
      busy = false
    }
  }

  async function create() {
    busy = true
    try {
      const tag = await oncreate(query.trim(), CRM_COLORS[tags.length % CRM_COLORS.length].value)
      await onchange([...value, tag.id])
      open = false
      query = ""
    } catch {
      // Die Meldung zeigt der Aufrufer.
    } finally {
      busy = false
    }
  }
</script>

<div class="tag-picker">
  <ul class="chips" aria-label="Tags">
    {#each assigned as t (t.id)}
      <li class="chip">
        <span class="crm-dot" data-crm-color={t.color} aria-hidden="true"></span>
        <span>{t.label}</span>
        <button type="button" class="chip-remove" aria-label={`Tag ${t.label} entfernen`} onclick={() => onchange(value.filter((id) => id !== t.id))}>
          <XIcon size={14} aria-hidden="true" />
        </button>
      </li>
    {/each}
  </ul>
  <Popover bind:open onOpenChange={(o) => { if (!o) query = "" }}>
    <PopoverTrigger class="quiet-button add-tag">+ Tag</PopoverTrigger>
    <PopoverContent class="tag-popover">
      <PopoverTitle class="sr-only">Tag hinzufügen</PopoverTitle>
      <Input type="text" bind:value={query} aria-label="Tag suchen" placeholder="Tag suchen…" autocomplete="off"
        onkeydown={(e) => {
          if (e.key !== "Enter") return
          e.preventDefault()
          if (choices.length === 1) void add(choices[0].id)
          else if (canCreate) void create()
        }} />
      <div class="options">
        {#each choices as t (t.id)}
          <button type="button" class="option" disabled={busy} onclick={() => add(t.id)}>
            <span class="crm-dot" data-crm-color={t.color} aria-hidden="true"></span>{t.label}
          </button>
        {/each}
        {#if canCreate}
          <button type="button" class="option create" disabled={busy} onclick={create}>„{query.trim()}“ anlegen</button>
        {:else if choices.length === 0}
          <p class="empty">Keine weiteren Tags.</p>
        {/if}
      </div>
    </PopoverContent>
  </Popover>
</div>

<style>
  .tag-picker {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    padding: 0.1rem 0.25rem 0.1rem 0.55rem;
    border: 1px solid var(--rule-soft);
    border-radius: 999px;
    background: var(--paper);
    font-size: 0.85rem;
  }
  .chip-remove {
    display: inline-grid;
    place-items: center;
    width: 1.35rem;
    height: 1.35rem;
    padding: 0;
    border: none;
    border-radius: 50%;
    background: transparent;
    color: var(--quiet);
    cursor: pointer;
  }
  .chip-remove:hover {
    color: var(--ink);
    background: var(--rule-soft);
  }
  :global(.add-tag) {
    font-size: 0.85rem;
  }
  :global(.tag-popover) {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    min-width: 15rem;
    padding: 0.6rem;
    background: var(--paper);
    border: var(--frame);
    box-shadow: 0 6px 18px rgb(0 0 0 / 0.12);
  }
  .options {
    display: flex;
    flex-direction: column;
    max-height: 14rem;
    overflow-y: auto;
  }
  .option {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.4rem 0.5rem;
    border: none;
    background: transparent;
    text-align: start;
    font: inherit;
    color: inherit;
    cursor: pointer;
  }
  .option:hover,
  .option:focus-visible {
    background: var(--rule-soft);
  }
  .create {
    font-weight: 600;
  }
  .empty {
    margin: 0.25rem 0.5rem;
    color: var(--quiet);
    font-size: 0.85rem;
  }
</style>
