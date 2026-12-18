<script lang="ts">
  import { Input } from "@ui-sdk/svelte/input"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { tick } from "svelte"
  import { toApiError } from "../../lib/api/client"
  import type { Customer } from "../../lib/api/generated/Customer"
  import { countries } from "../../lib/countries"
  import Locked from "./Locked.svelte"

  type Address = Pick<Customer, "street" | "postalCode" | "city" | "country">

  interface Props {
    value: Address
    locked?: boolean
    onsave: (value: Address) => Promise<unknown>
  }

  const { value, locked = false, onsave }: Props = $props()
  let editing = $state(false)
  let draft = $state<Address>({ street: "", postalCode: "", city: "", country: "DE" })
  let error = $state<string | null>(null)
  let saving = false
  let group = $state<HTMLElement | null>(null)

  const countryLabel = $derived(countries.find((c) => c.value === value.country)?.label ?? value.country)
  const shown = $derived(
    [value.street, [value.postalCode, value.city].filter(Boolean).join(" "), value.country !== "DE" && (value.street || value.city) ? countryLabel : ""]
      .filter(Boolean)
      .join(", "),
  )
  const same = (a: Address, b: Address) => a.street === b.street && a.postalCode === b.postalCode && a.city === b.city && a.country === b.country

  async function edit() {
    draft = { street: value.street, postalCode: value.postalCode, city: value.city, country: value.country }
    error = null
    editing = true
    await tick()
    group?.querySelector<HTMLElement>("input")?.focus()
  }

  function cancel() {
    editing = false
    error = null
  }

  async function commit() {
    if (!editing || saving) return
    if (same(draft, value)) {
      cancel()
      return
    }
    saving = true
    try {
      await onsave($state.snapshot(draft))
      editing = false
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
    } else if (e.key === "Enter" && e.target instanceof HTMLInputElement) {
      e.preventDefault()
      void commit()
    }
  }

  function focusout(e: FocusEvent) {
    const next = e.relatedTarget as Node | null
    if (next && group?.contains(next)) return
    // Popups der Länderauswahl liegen in der obersten Ebene; ihr Fokus zählt zur Gruppe.
    if (next instanceof Element && next.closest("[data-slot='select-content']")) return
    void commit()
  }
</script>

<div class="inline-field" data-invalid={error ? "" : undefined}>
  <dt>Adresse</dt>
  <dd>
    {#if locked}
      <span class="value">{shown || "—"}</span><Locked />
    {:else if editing}
      <div class="address-edit" role="group" aria-label="Adresse" bind:this={group} onfocusout={focusout}>
        <Input aria-label="Straße" bind:value={draft.street} autocomplete="off" onkeydown={keydown} />
        <div class="row">
          <Input aria-label="PLZ" bind:value={draft.postalCode} autocomplete="off" class="zip" onkeydown={keydown} />
          <Input aria-label="Ort" bind:value={draft.city} autocomplete="off" onkeydown={keydown} />
        </div>
        <Select bind:value={draft.country} items={countries}>
          <SelectTrigger aria-label="Land"><SelectValue /></SelectTrigger>
          <SelectContent>
            {#each countries as c (c.value)}<SelectItem value={c.value}>{c.label}</SelectItem>{/each}
          </SelectContent>
        </Select>
      </div>
      {#if error}<p class="field-error" role="alert">{error}</p>{/if}
    {:else}
      <button type="button" class="value editable" aria-label={`Adresse: ${shown || "leer"}, bearbeiten`} onclick={edit}>{shown || "—"}</button>
    {/if}
  </dd>
</div>

<style>
  .address-edit {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }
  .row {
    display: grid;
    grid-template-columns: 5.5rem 1fr;
    gap: 0.35rem;
  }
</style>
