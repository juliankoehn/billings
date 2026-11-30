<script lang="ts">
  import { useApi } from "../lib/api/client"

  interface Props {
    invoiceId: string
    version: number
  }

  const { invoiceId, version }: Props = $props()
  const api = useApi()
  let pages = $state<string[]>([])
  let failed = $state<string | null>(null)

  $effect(() => {
    version
    const id = invoiceId
    api
      .invoicesPreview(id)
      .then((svgs) => {
        pages = svgs.map((svg) => `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`)
        failed = null
      })
      .catch((e) => (failed = String(e?.message ?? e)))
  })
</script>

<section class="preview" aria-label="Vorschau">
  {#if failed}
    <p class="muted">Vorschau nicht verfügbar: {failed}</p>
  {/if}
  {#each pages as src, i (i)}
    <img {src} alt={`Vorschau Seite ${i + 1}`} />
  {/each}
</section>

<style>
  .preview {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }
  img {
    width: 100%;
    background: white;
    box-shadow: 0 1px 4px var(--ui-shadow, rgb(0 0 0 / 0.2));
    border: 1px solid var(--ui-border);
  }
</style>
