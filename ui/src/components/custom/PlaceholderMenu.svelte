<script module lang="ts">
  import type { CustomField } from "../../lib/api/generated/CustomField"
  import type { CustomModel } from "../../lib/api/generated/CustomModel"

  export type PlaceholderScope = "invoice" | "offer"

  export const PREFIX: Record<CustomModel, string> = {
    customer: "kunde",
    article: "artikel",
    project: "projekt",
    offer: "angebot",
    invoice: "rechnung",
  }

  export const scopeModels = (scope: PlaceholderScope): CustomModel[] => ["customer", "project", scope]

  // Gleiches Muster wie `custom_text.rs` im Core.
  const TOKEN = /\{(?:kunde|artikel|projekt|angebot|rechnung)\.[a-z][a-z0-9_]{0,39}\}/g

  export function unknownPlaceholders(text: string, known: Set<string>): string[] {
    const found = new Set<string>()
    for (const [token] of text.matchAll(TOKEN)) if (!known.has(token)) found.add(token)
    return [...found]
  }

  export const unknownHint = (tokens: string[]) =>
    tokens.length ? `${tokens.length === 1 ? "Unbekanntes Feld" : "Unbekannte Felder"}: ${tokens.join(", ")}` : ""

  export const tokenOf = (f: CustomField) => `{${PREFIX[f.model]}.${f.key}}`
</script>

<script lang="ts">
  import { Menu, MenuContent, MenuGroup, MenuGroupLabel, MenuItem, MenuTrigger } from "@ui-sdk/svelte/menu"
  import { onMount, tick, type Snippet } from "svelte"
  import { useApi } from "../../lib/api/client"
  import { modelLabel } from "./labels"
  import { activeFields } from "./values"

  interface Props {
    scope: PlaceholderScope
    value: string
    label: string
    disabled?: boolean
    class?: string
    children: Snippet
  }

  let { scope, value = $bindable(), label, disabled = false, class: className, children }: Props = $props()
  const api = useApi()

  let groups = $state<{ model: CustomModel; fields: CustomField[] }[] | null>(null)
  let root = $state<HTMLElement | null>(null)
  let caret: [number, number] | null = null

  onMount(async () => {
    const models = scopeModels(scope)
    const lists = await Promise.all(models.map((m) => api.customFields(m)))
    groups = models.map((model, i) => ({ model, fields: activeFields(lists[i]) }))
  })

  const known = $derived(new Set(groups?.flatMap((g) => g.fields.map(tokenOf)) ?? []))
  const hint = $derived(groups ? unknownHint(unknownPlaceholders(value, known)) : "")
  const hasFields = $derived(groups?.some((g) => g.fields.length) ?? false)

  const textarea = () => root?.querySelector("textarea") ?? null

  function remember(event: FocusEvent) {
    const t = event.target
    if (t instanceof HTMLTextAreaElement) caret = [t.selectionStart, t.selectionEnd]
  }

  async function insert(token: string) {
    const [start, end] = caret ?? [value.length, value.length]
    value = value.slice(0, start) + token + value.slice(end)
    const at = start + token.length
    caret = [at, at]
    await tick()
    textarea()?.setSelectionRange(at, at)
  }
</script>

<div class={["placeholder-text", className]} bind:this={root} onfocusout={remember}>
  {@render children()}
  {#if !disabled}
    {#if hasFields}
      <Menu onAction={(token) => insert(token)}>
        <MenuTrigger class="quiet-button" aria-label={`Feld einfügen: ${label}`}>Feld einfügen</MenuTrigger>
        <MenuContent finalFocus={() => textarea()}>
          {#each groups ?? [] as g (g.model)}
            {#if g.fields.length}
              <MenuGroup>
                <MenuGroupLabel>{modelLabel(g.model)}</MenuGroupLabel>
                {#each g.fields as f (f.id)}
                  <MenuItem value={tokenOf(f)} label={f.label}>{f.label} <code>{tokenOf(f)}</code></MenuItem>
                {/each}
              </MenuGroup>
            {/if}
          {/each}
        </MenuContent>
      </Menu>
    {/if}
    {#if hint}<p class="hint" role="note">{hint}</p>{/if}
  {/if}
</div>

<style>
  .placeholder-text {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0.35rem;
  }
  .placeholder-text > :global([data-slot="field"]) {
    align-self: stretch;
  }
  .hint {
    margin: 0;
    font-size: 0.85rem;
    color: light-dark(#92400e, #fcd34d);
  }
  code {
    color: var(--quiet);
    font-size: 0.8rem;
  }
</style>
