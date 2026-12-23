<script module lang="ts">
  import type { CustomField } from "../../lib/api/generated/CustomField"
  import type { CustomModel } from "../../lib/api/generated/CustomModel"
  import { modelLabel } from "./labels"

  export type PlaceholderScope = "invoice" | "offer"

  export const PREFIX: Record<CustomModel, string> = {
    customer: "kunde",
    company: "kunde",
    person: "kunde",
    article: "artikel",
    project: "projekt",
    offer: "angebot",
    invoice: "rechnung",
    activity: "aktivitaet",
  }

  export const scopeModels = (scope: PlaceholderScope): CustomModel[] => ["customer", "project", scope]

  export const ATTENTION_PREFIX = "ansprechpartner"
  export const ATTENTION_FIXED = [
    { key: "name", label: "Name" },
    { key: "email", label: "E-Mail" },
    { key: "telefon", label: "Telefon" },
    { key: "position", label: "Position" },
  ]

  // Gleiches Muster wie `custom_text.rs` im Core.
  const TOKEN = /\{(?:kunde|artikel|projekt|angebot|rechnung|ansprechpartner)\.[a-z][a-z0-9_]{0,39}\}/g

  export function unknownPlaceholders(text: string, known: Set<string>): string[] {
    const found = new Set<string>()
    for (const [token] of text.matchAll(TOKEN)) if (!known.has(token)) found.add(token)
    return [...found]
  }

  export const unknownHint = (tokens: string[]) =>
    tokens.length ? `${tokens.length === 1 ? "Unbekanntes Feld" : "Unbekannte Felder"}: ${tokens.join(", ")}` : ""

  export const tokenOf = (f: CustomField) => `{${PREFIX[f.model]}.${f.key}}`

  type Item = { token: string; label: string }
  type Group = { id: string; label: string; items: Item[] }

  /**
   * Ein Eintrag je Platzhalter: Firmen- und Kontaktfeld mit gleichem Schlüssel teilen sich
   * `{kunde.…}`; dann gilt die Beschriftung des Firmenfelds.
   */
  function uniqueItems(fields: CustomField[], token: (f: CustomField) => string): Item[] {
    const byToken = new Map<string, CustomField>()
    for (const f of fields) {
      const t = token(f)
      const seen = byToken.get(t)
      if (!seen || (seen.appliesTo !== "company" && f.appliesTo === "company")) byToken.set(t, f)
    }
    return [...byToken].map(([t, f]) => ({ token: t, label: f.label }))
  }

  const PERIOD_VARIABLES = [
    { token: "{Leistungszeitraum}", label: "Leistungszeitraum" },
    { token: "{Monat}", label: "Monat" },
    { token: "{Quartal}", label: "Quartal" },
    { token: "{Jahr}", label: "Jahr" },
    { token: "{letzter Monat}", label: "Letzter Monat" },
  ]

  /** Menügruppen je Modell, dazu der Ansprechpartner aus festen Werten und Kontaktfeldern. */
  export function placeholderGroups(models: CustomModel[], lists: CustomField[][]): { groups: Group[]; known: Set<string> } {
    const groups: Group[] = models.map((model, i) => ({
      id: model,
      label: model === "customer" ? "Empfänger" : modelLabel(model),
      items: uniqueItems(lists[i], tokenOf),
    }))
    const known = new Set(groups.flatMap((g) => g.items.map((i) => i.token)))
    const customer = lists[models.indexOf("customer")] ?? []
    const attention = (key: string) => `{${ATTENTION_PREFIX}.${key}}`
    // Der Core kennt alle Kontaktfelder auch beim Ansprechpartner; das Menü zeigt nur die für Kontakte.
    for (const f of customer) known.add(attention(f.key))
    for (const f of ATTENTION_FIXED) known.add(attention(f.key))
    const fixedKeys = new Set(ATTENTION_FIXED.map((f) => f.key))
    groups.splice(1, 0, {
      id: ATTENTION_PREFIX,
      label: "Ansprechpartner",
      items: [
        ...ATTENTION_FIXED.map((f) => ({ token: attention(f.key), label: f.label })),
        ...uniqueItems(
          customer.filter((f) => f.appliesTo !== "company" && !fixedKeys.has(f.key)),
          (f) => attention(f.key),
        ),
      ],
    })
    return { groups, known }
  }
</script>

<script lang="ts">
  import { Menu, MenuContent, MenuGroup, MenuGroupLabel, MenuItem, MenuTrigger } from "@ui-sdk/svelte/menu"
  import { onMount, tick, type Snippet } from "svelte"
  import { useApi } from "../../lib/api/client"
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

  let menu = $state<ReturnType<typeof placeholderGroups> | null>(null)
  let root = $state<HTMLElement | null>(null)
  let caret: [number, number] | null = null

  onMount(async () => {
    const models = scopeModels(scope)
    const lists = await Promise.all(models.map((m) => api.customFields(m)))
    const fields = placeholderGroups(models, lists.map(activeFields))
    // Zeitraum-Variablen kennen nur Rechnungen (und ihre Vorlagen).
    if (scope === "invoice") fields.groups.push({ id: "period", label: "Zeitraum", items: PERIOD_VARIABLES })
    menu = fields
  })

  const hint = $derived(menu ? unknownHint(unknownPlaceholders(value, menu.known)) : "")
  const hasFields = $derived(menu?.groups.some((g) => g.items.length) ?? false)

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
          {#each menu?.groups ?? [] as g (g.id)}
            {#if g.items.length}
              <MenuGroup>
                <MenuGroupLabel>{g.label}</MenuGroupLabel>
                {#each g.items as i (i.token)}
                  <MenuItem value={i.token} label={i.label}>{i.label} <code>{i.token}</code></MenuItem>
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
