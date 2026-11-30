<script lang="ts">
  import { useRouter } from "../lib/router.svelte"
  import NewInvoiceDialog from "./NewInvoiceDialog.svelte"

  const router = useRouter()
  const items = [
    { href: "#/invoices", label: "Rechnungen", match: ["invoices", "invoice"] },
    { href: "#/customers", label: "Kunden", match: ["customers", "customer", "customerNew"] },
    { href: "#/products", label: "Produkte", match: ["products"] },
    { href: "#/settings", label: "Einstellungen", match: ["settings"] },
  ]
</script>

<header class="band">
  <a class="mark" href="#/invoices"><span class="r" aria-hidden="true">R</span>Billings</a>
  <nav aria-label="Hauptnavigation">
    {#each items as item (item.href)}
      <a href={item.href} aria-current={item.match.includes(router.route.name) ? "page" : undefined}>{item.label}</a>
    {/each}
  </nav>
  <div class="cta"><NewInvoiceDialog /></div>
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
  nav {
    display: flex;
    align-items: stretch;
  }
  nav a {
    display: flex;
    align-items: center;
    padding-inline: 1rem;
    font-weight: 600;
    color: var(--ink);
    text-decoration: none;
    border-bottom: 3px solid transparent;
    margin-bottom: -1.5px;
    transition: border-color 150ms ease-out, background-color 150ms ease-out;
  }
  nav a:hover {
    background: rgb(20 20 20 / 0.06);
  }
  nav a[aria-current="page"] {
    border-bottom-color: var(--ink);
  }
  nav a:focus-visible,
  .mark:focus-visible {
    outline: 2px solid var(--ink);
    outline-offset: -4px;
  }
  .cta {
    margin-left: auto;
    display: flex;
    align-items: center;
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
