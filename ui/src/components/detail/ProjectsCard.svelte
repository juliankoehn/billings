<script lang="ts">
  import { PlusIcon } from "@lucide/svelte"
  import { Button } from "@ui-sdk/svelte/button"
  import { useApi } from "../../lib/api/client"
  import type { ProjectOverview } from "../../lib/api/generated/ProjectOverview"
  import { formatMoney } from "../../lib/format"
  import ProjectDialog from "../project/ProjectDialog.svelte"
  import DetailCard from "./DetailCard.svelte"

  interface Props {
    customerId: string
    /** Neues Projekt anlegen (nur bei Rechnungsempfängern). */
    canCreate: boolean
  }

  const { customerId, canCreate }: Props = $props()
  const api = useApi()
  let rows = $state<ProjectOverview[]>([])
  let dialogOpen = $state(false)

  async function reload() {
    rows = await api.projectsOverview(customerId, true)
  }

  $effect(() => {
    void customerId
    void reload()
  })
</script>

<DetailCard card="projects" title="Projekte">
  {#snippet action()}
    {#if canCreate}
      <Button class="quiet-button icon-button" aria-label="Neues Projekt" onclick={() => (dialogOpen = true)}><PlusIcon size={16} aria-hidden="true" /></Button>
    {/if}
  {/snippet}
  {#if rows.length}
    <ul class="card-list" aria-label="Projekte">
      {#each rows as { project: p, stats: s } (p.id)}
        <li>
          <a href={`#/projects/${p.id}`}><span class="dot" style:background={p.color || "var(--quiet)"} aria-hidden="true"></span>{p.name}</a>
          <small>{p.status === "closed" ? "abgeschlossen" : `offen ${formatMoney(s.openGross)}`}</small>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="card-empty">Noch keine Projekte.</p>
  {/if}
</DetailCard>
{#if canCreate}<ProjectDialog bind:open={dialogOpen} project={null} {customerId} onsaved={reload} />{/if}

<style>
  .dot {
    display: inline-block;
    width: 0.6rem;
    height: 0.6rem;
    border-radius: 50%;
    margin-inline-end: 0.45rem;
  }
</style>
