<script lang="ts">
  import { FileText, Package, Settings, Users } from "@lucide/svelte"
  import { useRouter } from "../lib/router.svelte"

  const router = useRouter()
  const items = [
    { href: "#/invoices", label: "Rechnungen", icon: FileText, match: ["invoices", "invoice"] },
    { href: "#/customers", label: "Kunden", icon: Users, match: ["customers", "customer", "customerNew"] },
    { href: "#/products", label: "Produkte", icon: Package, match: ["products"] },
    { href: "#/settings", label: "Einstellungen", icon: Settings, match: ["settings"] },
  ]
</script>

<nav class="sidebar" aria-label="Hauptnavigation">
  <div class="brand">Billings</div>
  <ul>
    {#each items as item (item.href)}
      <li>
        <a href={item.href} aria-current={item.match.includes(router.route.name) ? "page" : undefined}>
          <item.icon aria-hidden="true" size={18} />
          {item.label}
        </a>
      </li>
    {/each}
  </ul>
</nav>

<style>
  .sidebar {
    width: 13rem;
    flex-shrink: 0;
    border-inline-end: 1px solid var(--ui-border);
    padding: 1rem 0.75rem;
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }
  .brand {
    font-weight: 700;
    font-size: 1.1rem;
    padding-inline: 0.5rem;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }
  a {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.45rem 0.6rem;
    border-radius: var(--ui-radius);
    color: var(--ui-foreground);
    text-decoration: none;
  }
  a:hover {
    background: var(--ui-muted);
  }
  a[aria-current="page"] {
    background: var(--ui-primary);
    color: var(--ui-primary-foreground);
    font-weight: 600;
  }
  a:focus-visible {
    outline: 2px solid var(--ui-ring);
    outline-offset: 2px;
  }
</style>
