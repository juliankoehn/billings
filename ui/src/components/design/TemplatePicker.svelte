<script lang="ts">
  import { Radio, RadioGroup } from "@ui-sdk/svelte/radio"
  import type { Layout } from "../../lib/api/generated/Layout"

  interface Props {
    value: Layout
    thumbnails: Partial<Record<Layout, string>>
    onchange: (layout: Layout) => void
  }

  const { value, thumbnails, onchange }: Props = $props()
  const id = $props.id()

  const layouts: { value: Layout; label: string; hint: string }[] = [
    { value: "classic", label: "Klassisch", hint: "DIN-Brief, ruhig und sachlich" },
    { value: "modern", label: "Modern", hint: "Farbbalken, kräftige Summe" },
    { value: "minimal", label: "Minimal", hint: "Viel Weißraum, feine Linien" },
    { value: "compact", label: "Kompakt", hint: "Kleiner, für lange Listen" },
  ]
</script>

<RadioGroup aria-label="Vorlage" {value} onValueChange={(v) => v && onchange(v as Layout)} class="templates">
  {#each layouts as layout (layout.value)}
    <Radio value={layout.value} aria-labelledby={`${id}-${layout.value}`} aria-describedby={`${id}-${layout.value}-hint`}>
      {#snippet render({ props, state })}
        <button {...props} type="button" class="tile" data-checked={state.checked ? "" : undefined}>
          <span class="thumb">
            {#if thumbnails[layout.value]}<img src={thumbnails[layout.value]} alt="" />{/if}
          </span>
          <span class="name" id={`${id}-${layout.value}`}>{layout.label}</span>
          <span class="hint" id={`${id}-${layout.value}-hint`}>{layout.hint}</span>
        </button>
      {/snippet}
    </Radio>
  {/each}
</RadioGroup>

<style>
  :global(.templates) {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 0.75rem;
  }
  .tile {
    all: unset;
    display: grid;
    gap: 0.25rem;
    padding: 0.5rem;
    border: 1.5px solid var(--rule);
    background: var(--paper);
    cursor: pointer;
    transition: border-color var(--t-fast, 140ms) ease-out, transform var(--t-fast, 140ms) ease-out;
  }
  .tile:hover {
    border-color: var(--ink);
  }
  .tile[data-checked] {
    border-color: var(--ink);
    box-shadow: inset 0 0 0 2px var(--band);
  }
  .tile:focus-visible {
    outline: 2px solid var(--ink);
    outline-offset: 2px;
  }
  .thumb {
    aspect-ratio: 210 / 297;
    background: #fff;
    border: 1px solid var(--rule-soft);
    overflow: hidden;
    display: block;
  }
  .thumb img {
    width: 100%;
    display: block;
  }
  .name {
    font-weight: 600;
  }
  .hint {
    font-size: 0.75rem;
    color: var(--quiet);
  }
</style>
