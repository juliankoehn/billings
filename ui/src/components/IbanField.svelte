<script lang="ts">
  import { Check } from "@lucide/svelte"
  import { Field, FieldDescription, FieldError, FieldLabel } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import { useApi } from "../lib/api/client"
  import type { IbanCheck } from "../lib/api/generated/IbanCheck"

  interface Props {
    value: string
    error?: string
    class?: string
  }

  let { value = $bindable(), error, class: className }: Props = $props()
  const api = useApi()
  let check = $state<IbanCheck | null>(null)
  let request = 0

  $effect(() => {
    const current = value
    const n = ++request
    api.paymentCheckIban(current).then((c) => {
      if (n === request) check = c
    })
  })

  const group = (raw: string) =>
    raw
      .replace(/[\s-]/g, "")
      .toUpperCase()
      .replace(/(.{4})(?=.)/g, "$1 ")

  // Formatiert beim Tippen in Vierergruppen und hält den Cursor hinter demselben Zeichen.
  function oninput(event: Event) {
    const el = event.currentTarget as HTMLInputElement
    const caret = el.selectionStart ?? el.value.length
    const before = el.value.slice(0, caret).replace(/[\s-]/g, "").length
    const formatted = group(el.value)
    const pos = before === 0 ? 0 : before + Math.floor((before - 1) / 4)
    el.value = formatted
    el.setSelectionRange(pos, pos)
    value = formatted
  }

  const shown = $derived(group(value))
  const message = $derived(error ?? (check?.state === "invalid" ? (check.message ?? "IBAN ist ungültig") : undefined))
</script>

<Field invalid={message ? true : undefined} class={className}>
  <FieldLabel>IBAN</FieldLabel>
  <Input value={shown} {oninput} autocomplete="off" spellcheck="false" placeholder="DE00 0000 0000 0000 0000 00" class="iban-input" />
  {#if message}
    <FieldError match>{message}</FieldError>
  {:else if check?.state === "valid"}
    <FieldDescription class="iban-ok"><Check size={14} aria-hidden="true" />Gültige IBAN{check.country ? ` · ${check.country}` : ""}</FieldDescription>
  {:else if check?.state === "incomplete" && check.message}
    <FieldDescription>{check.message}</FieldDescription>
  {/if}
</Field>

<style>
  :global(.iban-input) {
    font-variant-numeric: tabular-nums;
    letter-spacing: 0.02em;
  }
  :global(.iban-ok) {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    color: var(--ink);
  }
</style>
