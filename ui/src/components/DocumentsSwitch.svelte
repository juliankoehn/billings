<script lang="ts">
  interface Props {
    current: "invoices" | "offers"
  }

  const { current }: Props = $props()
</script>

<nav class="switch" aria-label="Vorgangsart">
  <a href="#/invoices" aria-current={current === "invoices" ? "page" : undefined}>Rechnungen</a>
  <a href="#/offers" aria-current={current === "offers" ? "page" : undefined}>Angebote</a>
</nav>

<style>
  .switch {
    display: inline-flex;
    border: var(--frame);
  }
  a {
    padding: 0.35rem 0.9rem;
    color: var(--ink);
    text-decoration: none;
    font-weight: 600;
    font-size: 0.9rem;
  }
  a + a {
    border-left: var(--frame);
  }
  a[aria-current="page"] {
    background: var(--ink);
    color: var(--paper);
  }
</style>
