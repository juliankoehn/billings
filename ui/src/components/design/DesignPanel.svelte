<script lang="ts">
  import { onDestroy, onMount } from "svelte"
  import { useApi } from "../../lib/api/client"
  import type { InvoiceDesign } from "../../lib/api/generated/InvoiceDesign"
  import type { Layout } from "../../lib/api/generated/Layout"
  import type { LetterheadSlot } from "../../lib/api/generated/LetterheadSlot"
  import type { Settings } from "../../lib/api/generated/Settings"
  import { createErrors } from "../../lib/errors.svelte"
  import { toast } from "../../lib/toast"
  import DesignControls from "./DesignControls.svelte"
  import TemplatePicker from "./TemplatePicker.svelte"

  const api = useApi()
  const errors = createErrors()
  const LAYOUTS: Layout[] = ["classic", "modern", "minimal", "compact"]
  const HEX = /^#[0-9a-fA-F]{6}$/

  let settings = $state<Settings | null>(null)
  let design = $state<InvoiceDesign | null>(null)
  let accentText = $state("")
  let accentError = $state<string | undefined>()
  let pages = $state<string[]>([])
  let thumbnails = $state<Partial<Record<Layout, string>>>({})
  let lastSaved = ""
  let lastLook = ""
  let previewSeq = 0
  let timers: ReturnType<typeof setTimeout>[] = []

  const toUri = (svg: string) => `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`

  onMount(async () => {
    const loaded = await api.settingsGet()
    settings = loaded
    design = structuredClone(loaded.design)
    accentText = design.accent
    lastSaved = JSON.stringify(design)
  })
  onDestroy(() => {
    timers.forEach(clearTimeout)
    // Das Panel wird beim Tabwechsel abgebaut; eine noch offene Änderung wird trotzdem gespeichert.
    if (pending()) void save()
  })

  const pending = () => design !== null && JSON.stringify(design) !== lastSaved

  function later(slot: number, ms: number, fn: () => void) {
    clearTimeout(timers[slot])
    timers[slot] = setTimeout(fn, ms)
  }

  $effect(() => {
    if (!design) return
    const json = JSON.stringify(design)
    later(0, 250, refreshPreview)
    if (json !== lastSaved) later(1, 400, save)
    const look = JSON.stringify({ ...design, layout: null })
    if (look !== lastLook) {
      lastLook = look
      later(2, 600, refreshThumbnails)
    }
  })

  async function refreshPreview() {
    if (!design) return
    const seq = ++previewSeq
    try {
      const svgs = await api.designPreview($state.snapshot(design))
      if (seq === previewSeq) pages = svgs.map(toUri)
    } catch (e) {
      errors.take(e)
    }
  }

  async function refreshThumbnails() {
    if (!design) return
    const base = $state.snapshot(design)
    const entries = await Promise.all(
      LAYOUTS.map(async (layout) => {
        try {
          const [first] = await api.designPreview({ ...base, layout })
          return [layout, first ? toUri(first) : ""] as const
        } catch {
          return [layout, ""] as const
        }
      }),
    )
    thumbnails = Object.fromEntries(entries)
  }

  let saving: Promise<void> = Promise.resolve()

  // Nacheinander, damit ein älterer Stand nie nach einem neueren ankommt.
  function save(): Promise<void> {
    saving = saving.then(writeDesign)
    return saving
  }

  function flush(): Promise<void> {
    clearTimeout(timers[1])
    return pending() ? save() : saving
  }

  async function writeDesign() {
    if (!design || !pending()) return
    const next = $state.snapshot(design)
    try {
      const current = await api.settingsGet()
      settings = await api.settingsSave({ ...current, design: next })
      lastSaved = JSON.stringify(next)
      errors.clear()
      toast("Design gespeichert")
    } catch (e) {
      errors.take(e)
    }
  }

  function setAccent(text: string) {
    accentText = text
    if (!design) return
    if (HEX.test(text)) {
      accentError = undefined
      design.accent = text.toLowerCase()
    } else {
      accentError = "Farbe als Hexwert angeben, z. B. #1e4078"
    }
  }

  // Nur Briefpapier, Kopf/Fuß und Logo kommen vom Server; lokale, noch ungespeicherte Änderungen bleiben.
  function adopt(next: Settings) {
    settings = next
    if (design) {
      design.letterheadFirst = next.design.letterheadFirst
      design.letterheadFollowing = next.design.letterheadFollowing
      if (!next.design.letterheadFirst) {
        design.showHeader = true
        design.showFooter = true
      }
    }
    lastSaved = JSON.stringify(next.design)
    errors.clear()
  }

  async function run(action: () => Promise<Settings | null>, message: string) {
    try {
      await flush()
      const next = await action()
      if (!next) return
      adopt(next)
      void refreshPreview()
      void refreshThumbnails()
      toast(message)
    } catch (e) {
      errors.take(e)
    }
  }

  const chooseLogo = () =>
    run(async () => {
      const path = await api.pickLogoFile()
      return path ? api.settingsSetLogo(path) : null
    }, "Logo übernommen")
  const clearLogo = () => run(() => api.settingsClearLogo(), "Logo entfernt")
  const setLetterhead = (slot: LetterheadSlot) =>
    run(async () => {
      const path = await api.pickLetterheadFile()
      return path ? api.designSetLetterhead(slot, path) : null
    }, "Briefpapier übernommen")
  const clearLetterhead = (slot: LetterheadSlot) => run(() => api.designClearLetterhead(slot), "Briefpapier entfernt")

  const fieldError = (field: string) => (field === "design.accent" && accentError) || errors.for(field)
</script>

{#if design && settings}
  <div class="design">
    <div class="controls">
      <p class="hint">Gilt für neue Rechnungen. Bereits gestellte Rechnungen behalten ihr Aussehen.</p>
      <TemplatePicker value={design.layout} {thumbnails} onchange={(layout) => design && (design.layout = layout)} />
      <DesignControls
        bind:design
        {accentText}
        logoFile={settings.logoFile}
        error={fieldError}
        onaccent={setAccent}
        onchooselogo={chooseLogo}
        onclearlogo={clearLogo}
        onsetletterhead={setLetterhead}
        onclearletterhead={clearLetterhead}
      />
    </div>
    <div class="preview" aria-label="Vorschau" role="region">
      {#each pages as src, i (i)}
        <img {src} alt={`Vorschau Seite ${i + 1}`} />
      {/each}
    </div>
  </div>
{/if}

<style>
  .design {
    display: grid;
    grid-template-columns: minmax(22rem, 30rem) minmax(0, 1fr);
    gap: 2.5rem;
    align-items: start;
    padding-block: 1rem;
  }
  .controls {
    display: grid;
    gap: 1.25rem;
  }
  .hint {
    margin: 0;
    padding: 0.6rem 0.8rem;
    background: var(--ui-muted);
    border-left: 3px solid var(--band);
    font-size: 0.85rem;
  }
  .preview {
    position: sticky;
    top: 1rem;
    display: grid;
    gap: 1rem;
    max-width: 40rem;
  }
  .preview img {
    width: 100%;
    display: block;
    background: #fff;
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.08), 0 8px 24px rgb(0 0 0 / 0.08);
  }
  @media (max-width: 1100px) {
    .design {
      grid-template-columns: minmax(0, 1fr);
    }
    .preview {
      position: static;
    }
  }
</style>
