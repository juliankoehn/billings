<script lang="ts">
  import { Input } from "@ui-sdk/svelte/input"
  import { Textarea } from "@ui-sdk/svelte/textarea"
  import { tick } from "svelte"
  import { toApiError } from "../../lib/api/client"
  import Locked from "./Locked.svelte"

  interface Props {
    label: string
    /** Wert zum Bearbeiten (und zur Anzeige, wenn `display` fehlt). */
    value: string
    display?: string
    multiline?: boolean
    locked?: boolean
    inputmode?: "text" | "decimal" | "numeric" | "email" | "tel" | "url"
    onsave: (value: string) => Promise<unknown>
  }

  const { label, value, display, multiline = false, locked = false, inputmode, onsave }: Props = $props()
  let editing = $state(false)
  let draft = $state("")
  let error = $state<string | null>(null)
  let saving = false
  let field = $state<HTMLElement | null>(null)
  const shown = $derived(display ?? value)

  async function edit() {
    draft = value
    error = null
    editing = true
    await tick()
    field?.querySelector<HTMLElement>("input, textarea")?.focus()
  }

  function cancel() {
    editing = false
    error = null
  }

  async function commit() {
    if (!editing || saving) return
    if (draft === value) {
      cancel()
      return
    }
    saving = true
    try {
      await onsave(draft)
      editing = false
      error = null
    } catch (e) {
      const err = toApiError(e)
      error = err.issues[0]?.message ?? err.message
    } finally {
      saving = false
    }
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault()
      e.stopPropagation()
      cancel()
    } else if (e.key === "Enter" && !(multiline && e.shiftKey)) {
      e.preventDefault()
      void commit()
    }
  }
</script>

<div class="inline-field" data-invalid={error ? "" : undefined}>
  <dt>{label}</dt>
  <dd bind:this={field}>
    {#if locked}
      <span class="value">{shown || "—"}</span><Locked />
    {:else if editing}
      {#if multiline}
        <Textarea aria-label={label} bind:value={draft} rows={3} aria-invalid={error ? "true" : undefined} onkeydown={keydown} onblur={() => void commit()} />
      {:else}
        <Input aria-label={label} bind:value={draft} {inputmode} autocomplete="off" aria-invalid={error ? "true" : undefined} onkeydown={keydown} onblur={() => void commit()} />
      {/if}
      {#if error}<p class="field-error" role="alert">{error}</p>{/if}
    {:else}
      <button type="button" class="value editable" aria-label={`${label}: ${shown || "leer"}, bearbeiten`} onclick={edit}>{shown || "—"}</button>
    {/if}
  </dd>
</div>
