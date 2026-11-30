<script lang="ts">
  import { onDestroy, untrack } from "svelte"
  import { Toast, ToastClose, ToastDescription, ToastRegion, ToastTitle } from "@ui-sdk/svelte/toast"
  import Sidebar from "./components/Sidebar.svelte"
  import { toast } from "./lib/toast"
  import { type BillingsApi, setApi } from "./lib/api/client"
  import { createRouter, setRouter } from "./lib/router.svelte"
  import CustomerForm from "./routes/CustomerForm.svelte"
  import Customers from "./routes/Customers.svelte"
  import InvoiceEditor from "./routes/InvoiceEditor.svelte"
  import Invoices from "./routes/Invoices.svelte"
  import Products from "./routes/Products.svelte"
  import Settings from "./routes/Settings.svelte"

  interface Props {
    api: BillingsApi
  }

  const props: Props = $props()
  setApi(untrack(() => props.api))
  const router = createRouter()
  setRouter(router)
  onDestroy(() => router.destroy())
</script>

<div class="shell">
  <Sidebar />
  <main>
    {#if router.route.name === "invoices"}
      <Invoices />
    {:else if router.route.name === "invoice"}
      {#key router.route.id}<InvoiceEditor id={router.route.id} />{/key}
    {:else if router.route.name === "customers"}
      <Customers />
    {:else if router.route.name === "customerNew"}
      <CustomerForm />
    {:else if router.route.name === "customer"}
      {#key router.route.id}<CustomerForm id={router.route.id} />{/key}
    {:else if router.route.name === "products"}
      <Products />
    {:else if router.route.name === "settings"}
      <Settings />
    {/if}
  </main>
</div>

<ToastRegion toaster={toast}>
  <Toast>
    <div data-slot="stack">
      <ToastTitle />
      <ToastDescription />
    </div>
    <ToastClose aria-label="Schließen" />
  </Toast>
</ToastRegion>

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
