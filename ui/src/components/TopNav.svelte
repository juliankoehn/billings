<script lang="ts">
  import {
    NavigationMenu,
    NavigationMenuContent,
    NavigationMenuItem,
    NavigationMenuLink,
    NavigationMenuList,
    NavigationMenuTrigger,
    NavigationMenuViewport,
  } from "@ui-sdk/svelte/navigation-menu"
  import { useActivities } from "../lib/activities.svelte"
  import { isDesktop, isMac } from "../lib/desktop"
  import { useRouter } from "../lib/router.svelte"
  import NewInvoiceDialog from "./NewInvoiceDialog.svelte"
  import TimerBadge from "./TimerBadge.svelte"
  import WindowControls from "./WindowControls.svelte"

  const router = useRouter()
  const activities = useActivities()
  type Entry = { href: string; label: string; match: string[]; badge?: boolean }
  type Group = { value: string; label: string; entries: Entry[] }
  const before: Group[] = [
    {
      value: "documents",
      label: "Vorgänge",
      entries: [
        { href: "#/invoices", label: "Rechnungen", match: ["invoices", "invoice", "recurring", "recurringEdit"] },
        { href: "#/offers", label: "Angebote", match: ["offers", "offer"] },
      ],
    },
  ]
  const projects: Entry = { href: "#/projects", label: "Projekte", match: ["projects", "project"] }
  const crm: Group = {
    value: "crm",
    label: "CRM",
    entries: [
      { href: "#/companies", label: "Firmen", match: ["companies", "company", "companyNew"] },
      { href: "#/contacts", label: "Kontakte", match: ["contacts", "contact", "contactNew"] },
      { href: "#/activities", label: "Aktivitäten", match: ["activities"], badge: true },
    ],
  }
  const after: Entry[] = [
    { href: "#/report", label: "Auswertung", match: ["report"] },
    { href: "#/products", label: "Produkte", match: ["products"] },
    { href: "#/settings", label: "Einstellungen", match: ["settings"] },
  ]
  const isCurrent = (match: string[]) => match.includes(router.route.name)
  const groupActive = (g: Group) => g.entries.some((e) => isCurrent(e.match))
</script>

{#snippet group(g: Group)}
  <NavigationMenuItem value={g.value}>
    <NavigationMenuTrigger aria-current={groupActive(g) ? "true" : undefined}>
      {g.label}{#if g.entries.some((e) => e.badge) && activities.overdue > 0}<span class="sr-only">, {activities.overdue} überfällig</span><span class="badge" data-overdue-badge aria-hidden="true">{activities.overdue}</span>{/if}
    </NavigationMenuTrigger>
    <NavigationMenuContent>
      <ul>
        {#each g.entries as e (e.href)}
          <li>
            <NavigationMenuLink href={e.href} current={isCurrent(e.match)}>
              {e.label}{#if e.badge && activities.overdue > 0}<span class="sr-only">, {activities.overdue} überfällig</span><span class="badge" aria-hidden="true">{activities.overdue}</span>{/if}
            </NavigationMenuLink>
          </li>
        {/each}
      </ul>
    </NavigationMenuContent>
  </NavigationMenuItem>
{/snippet}
{#snippet link(item: Entry)}
  <NavigationMenuItem>
    <NavigationMenuLink href={item.href} current={isCurrent(item.match)}>{item.label}</NavigationMenuLink>
  </NavigationMenuItem>
{/snippet}

<header class="band" data-tauri-drag-region data-frame={isDesktop ? (isMac ? "mac" : "custom") : undefined}>
  <a class="mark" href="#/invoices"><span class="r" aria-hidden="true">R</span>Billings</a>
  <NavigationMenu aria-label="Hauptnavigation" class="nav">
    <NavigationMenuList>
      {#each before as g (g.value)}{@render group(g)}{/each}
      {@render link(projects)}
      {@render group(crm)}
      {#each after as item (item.href)}{@render link(item)}{/each}
    </NavigationMenuList>
    <NavigationMenuViewport sideOffset={6} />
  </NavigationMenu>
  <div class="cta" data-tauri-drag-region><TimerBadge /><NewInvoiceDialog /></div>
  {#if isDesktop && !isMac}<WindowControls />{/if}
</header>

<style>
  .band {
    position: sticky;
    top: 0;
    z-index: 10;
    background: var(--band);
    height: 64px;
    display: flex;
    align-items: stretch;
    gap: 2.5rem;
    padding-inline: max(2.5rem, calc((100% - 1320px) / 2));
    border-bottom: 1.5px solid var(--ink);
  }
  .band[data-frame="custom"] {
    padding-inline-end: 0;
  }
  .band[data-frame="mac"] {
    padding-inline-start: max(5.5rem, calc((100% - 1320px) / 2));
  }
  .mark {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    font-family: "Barlow Semi Condensed", "Barlow", sans-serif;
    font-weight: 700;
    font-size: 1.35rem;
    text-decoration: none;
    color: var(--ink);
  }
  .r {
    display: grid;
    place-items: center;
    width: 1.75rem;
    height: 1.75rem;
    border: 2.5px solid var(--ink);
    font-size: 1.05rem;
    line-height: 1;
  }
  .band :global(.nav) {
    display: flex;
    align-items: stretch;
  }
  .band :global(.nav > [data-slot="navigation-menu-list"]) {
    align-items: stretch;
    gap: 0;
  }
  .band :global(.nav > [data-slot="navigation-menu-list"] > li) {
    display: flex;
  }
  .band :global(.nav > ul > li > :is([data-slot="navigation-menu-trigger"], [data-slot="navigation-menu-link"])) {
    height: auto;
    padding-inline: 1rem;
    font-size: inherit;
    font-weight: 600;
    color: var(--ink);
    border-radius: 0;
    border-bottom: 3px solid transparent;
    margin-bottom: -1.5px;
    transition: border-color 150ms ease-out, background-color 150ms ease-out;
  }
  .band :global(.nav [data-slot="navigation-menu-trigger"]::after) {
    color: var(--ink);
  }
  .band :global(.nav > ul > li > :is([data-slot="navigation-menu-trigger"], [data-slot="navigation-menu-link"]):is(:hover, [data-open])) {
    background: rgb(20 20 20 / 0.06);
  }
  .band :global(.nav > ul > li > [data-slot="navigation-menu-link"][data-current]) {
    background: transparent;
  }
  .band :global(.nav > ul > li > :is([aria-current="page"], [aria-current="true"])) {
    border-bottom-color: var(--ink);
  }
  .band :global(.nav [data-slot="navigation-menu-viewport"]) {
    border: var(--frame);
    border-radius: 0;
    box-shadow: 4px 4px 0 var(--ink);
  }
  .band :global(.nav [data-slot="navigation-menu-content"] ul) {
    width: 12rem;
  }
  .band :global(.nav [data-slot="navigation-menu-content"] [data-slot="navigation-menu-link"]) {
    border-radius: 0;
    font-weight: 600;
    color: var(--ink);
    border-inline-start: 3px solid transparent;
  }
  .band :global(.nav [data-slot="navigation-menu-content"] [data-slot="navigation-menu-link"][aria-current="page"]) {
    border-inline-start-color: var(--ink);
  }
  .band :global(.nav :is([data-slot="navigation-menu-trigger"], [data-slot="navigation-menu-link"]):focus-visible),
  .mark:focus-visible {
    outline: 2px solid var(--ink);
    outline-offset: -4px;
  }
  .badge {
    display: inline-grid;
    place-items: center;
    min-width: 1.15rem;
    height: 1.15rem;
    margin-inline-start: 0.4rem;
    padding-inline: 0.3rem;
    border-radius: 999px;
    background: var(--alert);
    color: #fff;
    font-size: 0.7rem;
    font-weight: 700;
    line-height: 1;
  }
  .cta {
    flex: 1;
    justify-content: flex-end;
    display: flex;
    align-items: center;
    gap: 0.75rem;
  }
  .cta :global(.new-invoice) {
    background: var(--ink);
    color: var(--band);
    border-color: var(--ink);
    font-weight: 700;
    height: calc(var(--ui-spacing) * 9.5);
    padding-inline: 1.1rem;
  }
  .cta :global(.new-invoice:hover) {
    background: #2a2a2a;
  }
  .cta :global(.new-invoice:focus-visible) {
    outline: 2px solid var(--ink);
    outline-offset: 3px;
  }
</style>
