<script lang="ts">
  import { onDestroy } from "svelte"
  import Sidebar from "./components/Sidebar.svelte"
  import { type BillingsApi, setApi } from "./lib/api/client"
  import { createRouter, setRouter } from "./lib/router.svelte"
  import Customers from "./routes/Customers.svelte"
  import Invoices from "./routes/Invoices.svelte"
  import Settings from "./routes/Settings.svelte"

  interface Props {
    api: BillingsApi
  }

  const props: Props = $props()
  setApi(props.api)
  const router = createRouter()
  setRouter(router)
  onDestroy(() => router.destroy())
</script>

<div class="shell">
  <Sidebar />
  <main>
    {#if router.route.name === "invoices"}
      <Invoices />
    {:else if router.route.name === "customers"}
      <Customers />
    {:else if router.route.name === "settings"}
      <Settings />
    {/if}
  </main>
</div>

<style>
  .shell {
    display: flex;
    min-height: 100vh;
  }
  main {
    flex: 1;
    min-width: 0;
    padding: 1.5rem 2rem;
  }
</style>
