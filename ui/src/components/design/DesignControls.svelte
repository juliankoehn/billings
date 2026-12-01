<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { Field, FieldDescription, FieldError, FieldLabel } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/svelte/segmented-control"
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { Slider, SliderControl, SliderIndicator, SliderThumb, SliderTrack, SliderValue } from "@ui-sdk/svelte/slider"
  import { Switch, SwitchThumb } from "@ui-sdk/svelte/switch"
  import type { FontChoice } from "../../lib/api/generated/FontChoice"
  import type { InvoiceDesign } from "../../lib/api/generated/InvoiceDesign"
  import type { LetterheadSlot } from "../../lib/api/generated/LetterheadSlot"
  import type { LogoPosition } from "../../lib/api/generated/LogoPosition"
  import type { TableStyle } from "../../lib/api/generated/TableStyle"

  interface Props {
    design: InvoiceDesign
    accentText: string
    logoFile: string | null
    error: (field: string) => string | undefined
    onaccent: (text: string) => void
    onchooselogo: () => void
    onclearlogo: () => void
    onsetletterhead: (slot: LetterheadSlot) => void
    onclearletterhead: (slot: LetterheadSlot) => void
  }

  let {
    design = $bindable(),
    accentText,
    logoFile,
    error,
    onaccent,
    onchooselogo,
    onclearlogo,
    onsetletterhead,
    onclearletterhead,
  }: Props = $props()

  const suggestions = ["#1e4078", "#141414", "#0f766e", "#b45309", "#7c3aed", "#be123c"]
  const fonts: { value: FontChoice; label: string }[] = [
    { value: "sourceSans3", label: "Source Sans 3" },
    { value: "ibmPlexSans", label: "IBM Plex Sans" },
    { value: "barlow", label: "Barlow" },
    { value: "lato", label: "Lato" },
    { value: "libreBaskerville", label: "Libre Baskerville (Serif)" },
  ]
  const slots: { slot: LetterheadSlot; label: string; key: "letterheadFirst" | "letterheadFollowing" }[] = [
    { slot: "first", label: "erste Seite", key: "letterheadFirst" },
    { slot: "following", label: "Folgeseiten", key: "letterheadFollowing" },
  ]
  const hasLetterhead = $derived(design.letterheadFirst !== null)
</script>

<section class="group">
  <h3>Farbe</h3>
  <Field invalid={error("design.accent") ? true : undefined}>
    <FieldLabel>Akzentfarbe (Hex)</FieldLabel>
    <div class="color-row">
      <input
        type="color"
        aria-label="Akzentfarbe wählen"
        value={/^#[0-9a-fA-F]{6}$/.test(accentText) ? accentText : design.accent}
        oninput={(e) => onaccent(e.currentTarget.value)}
      />
      <Input value={accentText} oninput={(e: Event) => onaccent((e.currentTarget as HTMLInputElement).value)} spellcheck="false" />
    </div>
    {#if error("design.accent")}<FieldError match>{error("design.accent")}</FieldError>{/if}
  </Field>
  <div class="swatches" role="group" aria-label="Farbvorschläge">
    {#each suggestions as color (color)}
      <button
        type="button"
        class="swatch"
        style:background={color}
        aria-label={`Farbe ${color}`}
        aria-pressed={design.accent.toLowerCase() === color}
        onclick={() => onaccent(color)}
      ></button>
    {/each}
  </div>
</section>

<section class="group">
  <h3>Schrift</h3>
  <Field>
    <FieldLabel>Schriftart</FieldLabel>
    <Select
      value={design.font}
      onValueChange={(v) => v && (design.font = v as FontChoice)}
      items={fonts}
    >
      <SelectTrigger><SelectValue /></SelectTrigger>
      <SelectContent>
        {#each fonts as f (f.value)}<SelectItem value={f.value}>{f.label}</SelectItem>{/each}
      </SelectContent>
    </Select>
  </Field>
</section>

<section class="group">
  <h3>Logo</h3>
  <div class="file-row">
    <span class="file">{logoFile ?? "Kein Logo"}</span>
    <Button type="button" onclick={onchooselogo}>{logoFile ? "Logo ersetzen…" : "Logo wählen…"}</Button>
    {#if logoFile}<Button type="button" data-variant="ghost" onclick={onclearlogo}>Logo entfernen</Button>{/if}
  </div>
  <Field>
    <FieldLabel>Position</FieldLabel>
    <SegmentedControl
      aria-label="Logo-Position"
      value={design.logoPosition}
      onValueChange={(v) => v && (design.logoPosition = v as LogoPosition)}
    >
      <SegmentedControlIndicator />
      <SegmentedControlItem value="left">Links</SegmentedControlItem>
      <SegmentedControlItem value="center">Mitte</SegmentedControlItem>
      <SegmentedControlItem value="right">Rechts</SegmentedControlItem>
    </SegmentedControl>
  </Field>
  <Field>
    <FieldLabel>Logo-Höhe</FieldLabel>
    <Slider
      value={design.logoHeightMm}
      min={10}
      max={35}
      step={1}
      format={(v: number) => `${v} mm`}
      onValueCommit={(v) => (design.logoHeightMm = Array.isArray(v) ? v[0] : v)}
    >
      <SliderValue />
      <SliderControl>
        <SliderTrack>
          <SliderIndicator />
          <SliderThumb />
        </SliderTrack>
      </SliderControl>
    </Slider>
    {#if design.layout === "modern"}<FieldDescription>Im Layout Modern höchstens 24 mm.</FieldDescription>{/if}
  </Field>
</section>

<section class="group">
  <h3>Tabelle</h3>
  <SegmentedControl
    aria-label="Tabellenstil"
    value={design.tableStyle}
    onValueChange={(v) => v && (design.tableStyle = v as TableStyle)}
  >
    <SegmentedControlIndicator />
    <SegmentedControlItem value="lines">Linien</SegmentedControlItem>
    <SegmentedControlItem value="striped">Gestreift</SegmentedControlItem>
    <SegmentedControlItem value="plain">Schlicht</SegmentedControlItem>
  </SegmentedControl>
</section>

<section class="group">
  <h3>Briefpapier</h3>
  <p class="note">Eigenes Briefpapier als PDF, PNG oder JPG (A4). Es liegt hinter der Rechnung.</p>
  {#each slots as s (s.slot)}
    <div class="file-row">
      <span class="file">{s.label === "erste Seite" ? "Erste Seite" : "Folgeseiten"}: {design[s.key] ? "eigenes Briefpapier" : s.slot === "following" && hasLetterhead ? "wie erste Seite" : "keins"}</span>
      <Button type="button" aria-label={`Briefpapier ${s.label} hochladen`} onclick={() => onsetletterhead(s.slot)}>Hochladen…</Button>
      {#if design[s.key]}
        <Button type="button" data-variant="ghost" aria-label={`Briefpapier ${s.label} entfernen`} onclick={() => onclearletterhead(s.slot)}>Entfernen</Button>
      {/if}
    </div>
    {#if error(`design.${s.key}`)}<p class="error" role="alert">{error(`design.${s.key}`)}</p>{/if}
  {/each}
  <Field>
    <label class="switch-row">
      <Switch bind:checked={design.showHeader} disabled={!hasLetterhead}><SwitchThumb /></Switch>Kopfbereich anzeigen
    </label>
  </Field>
  <Field>
    <label class="switch-row">
      <Switch bind:checked={design.showFooter} disabled={!hasLetterhead}><SwitchThumb /></Switch>Fußzeile anzeigen
    </label>
    {#if !hasLetterhead}<FieldDescription>Nur mit eigenem Briefpapier abschaltbar.</FieldDescription>{/if}
  </Field>
</section>

<style>
  .group {
    display: grid;
    gap: 0.75rem;
    padding-block: 1rem;
    border-top: 1px solid var(--rule-soft);
  }
  .group:first-child {
    border-top: none;
    padding-top: 0;
  }
  h3 {
    margin: 0;
    font-size: 0.8rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--quiet);
  }
  .color-row {
    display: grid;
    grid-template-columns: 2.5rem 1fr;
    gap: 0.5rem;
  }
  input[type="color"] {
    inline-size: 2.5rem;
    block-size: 100%;
    min-block-size: 2.25rem;
    padding: 0;
    border: 1px solid var(--ui-input);
    background: none;
    cursor: pointer;
  }
  .swatches {
    display: flex;
    gap: 0.4rem;
  }
  .swatch {
    all: unset;
    inline-size: 1.6rem;
    block-size: 1.6rem;
    cursor: pointer;
    box-shadow: inset 0 0 0 1px rgb(0 0 0 / 0.15);
  }
  .swatch[aria-pressed="true"] {
    outline: 2px solid var(--ink);
    outline-offset: 2px;
  }
  .swatch:focus-visible {
    outline: 2px solid var(--band);
    outline-offset: 2px;
  }
  .file-row {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }
  .file {
    flex: 1;
    min-inline-size: 10rem;
    color: var(--quiet);
  }
  .note {
    margin: 0;
    color: var(--quiet);
    font-size: 0.85rem;
  }
  .error {
    margin: 0;
    color: var(--alert);
    font-size: 0.85rem;
  }
  .switch-row {
    display: flex;
    align-items: center;
    gap: 0.6rem;
  }
</style>
