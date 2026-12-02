<script lang="ts">
  import { Button } from "@ui-sdk/svelte/button"
  import { onMount } from "svelte"
  import { useApi } from "../../lib/api/client"
  import type { ProjectOverview } from "../../lib/api/generated/ProjectOverview"
  import { formatMoney } from "../../lib/format"
  import BudgetBar from "./BudgetBar.svelte"
  import ProjectDialog from "./ProjectDialog.svelte"

  interface Props {
    customerId: string
  }

  const { customerId }: Props = $props()
  const api = useApi()
  const id = $props.id()
  let rows = $state<ProjectOverview[]>([])
  let dialogOpen = $state(false)

  async function reload() {
    rows = await api.projectsOverview(customerId, false)
  }

  onMount(reload)
</script>

<section aria-labelledby={`${id}-title`} class="projects">
  <div class="head">
    <h2 id={`${id}-title`}>Projekte</h2>
    <Button onclick={() => (dialogOpen = true)}>Neues Projekt</Button>
  </div>
  {#if rows.length}
    <ul>
      {#each rows as { project: p, stats: s } (p.id)}
        <li style:--project={p.color}>
          <a href={`#/projects/${p.id}`} class="name">{p.name}{#if p.number}<span class="muted"> {p.number}</span>{/if}</a>
          <BudgetBar label={`Budget ${p.name}`} unit="eur" max={p.budgetAmount ? Number(p.budgetAmount) : null}
            segments={[{ value: Number(s.billedNet), tone: "solid", label: "abgerechnet" }]} />
          <span class="open">Offen {formatMoney(s.openGross)}</span>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="empty">Noch keine laufenden Projekte für diesen Kunden.</p>
  {/if}
</section>

<ProjectDialog bind:open={dialogOpen} project={null} {customerId} onsaved={reload} />

<style>
  .projects {
    margin-bottom: 2rem;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 0.75rem;
  }
  h2 {
    font-size: 1.15rem;
    margin: 0;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(16rem, 1fr));
    gap: 0.75rem;
  }
  li {
    display: grid;
    gap: 0.5rem;
    padding: 0.9rem 1rem;
    background: var(--paper);
    border: 1px solid var(--rule);
    border-left: 4px solid var(--project);
  }
  .name {
    font-weight: 600;
    color: inherit;
  }
  .muted,
  .open,
  .empty {
    color: var(--quiet);
    font-size: 0.85rem;
  }
</style>
