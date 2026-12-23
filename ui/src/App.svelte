<script lang="ts">
  import { onDestroy, onMount, untrack } from "svelte"
  import { Toast, ToastAction, ToastClose, ToastDescription, ToastRegion, ToastTitle } from "@ui-sdk/svelte/toast"
  import TopNav from "./components/TopNav.svelte"
  import { toast } from "./lib/toast"
  import { generateDue } from "./lib/recurring"
  import UpdateNotice from "./components/UpdateNotice.svelte"
  import { createUpdateState } from "./lib/update.svelte"
  import { restartApp, startAutoUpdate } from "./lib/updater"
  import { type BillingsApi, setApi } from "./lib/api/client"
  import { createRouter, setRouter } from "./lib/router.svelte"
  import { createTimer, setTimer } from "./lib/timer.svelte"
  import { createActivityCenter, setActivities } from "./lib/activities.svelte"
  import ActivityDialog from "./components/activity/ActivityDialog.svelte"
  import Companies from "./routes/Companies.svelte"
  import CompanyDetail from "./routes/CompanyDetail.svelte"
  import ContactDetail from "./routes/ContactDetail.svelte"
  import Contacts from "./routes/Contacts.svelte"
  import CustomerRedirect from "./routes/CustomerRedirect.svelte"
  import Activities from "./routes/Activities.svelte"
  import InvoiceEditor from "./routes/InvoiceEditor.svelte"
  import Invoices from "./routes/Invoices.svelte"
  import OfferEditor from "./routes/OfferEditor.svelte"
  import Offers from "./routes/Offers.svelte"
  import Recurring from "./routes/Recurring.svelte"
  import RecurringEditor from "./routes/RecurringEditor.svelte"
  import Report from "./routes/Report.svelte"
  import Products from "./routes/Products.svelte"
  import ProjectDetail from "./routes/ProjectDetail.svelte"
  import Projects from "./routes/Projects.svelte"
  import Settings from "./routes/Settings.svelte"

  interface Props {
    api: BillingsApi
  }

  const props: Props = $props()
  setApi(untrack(() => props.api))
  const router = createRouter()
  setRouter(router)
  onDestroy(() => router.destroy())
  const timer = createTimer(untrack(() => props.api))
  setTimer(timer)
  onMount(() => void timer.refresh())
  onMount(() => void generateDue(untrack(() => props.api)))
  onDestroy(() => timer.destroy())
  const activities = createActivityCenter(untrack(() => props.api))
  setActivities(activities)
  onMount(() => activities.start())
  onDestroy(() => activities.destroy())
  const update = createUpdateState()
  onMount(() => void startAutoUpdate(untrack(() => props.api), update))
</script>

<TopNav />
<div class="shell">
  <main>
    {#if router.route.name === "invoices"}
      <Invoices />
    {:else if router.route.name === "invoice"}
      {#key router.route.id}<InvoiceEditor id={router.route.id} />{/key}
    {:else if router.route.name === "recurring"}
      <Recurring />
    {:else if router.route.name === "recurringEdit"}
      {#key `${router.route.id}:${router.route.invoiceId}`}<RecurringEditor id={router.route.id} invoiceId={router.route.invoiceId} />{/key}
    {:else if router.route.name === "companies"}
      <Companies />
    {:else if router.route.name === "companyNew"}
      <Companies create />
    {:else if router.route.name === "company"}
      {#key router.route.id}<CompanyDetail id={router.route.id} />{/key}
    {:else if router.route.name === "contacts"}
      <Contacts />
    {:else if router.route.name === "contactNew"}
      <Contacts create />
    {:else if router.route.name === "contact"}
      {#key router.route.id}<ContactDetail id={router.route.id} />{/key}
    {:else if router.route.name === "customer"}
      {#key router.route.id}<CustomerRedirect id={router.route.id} />{/key}
    {:else if router.route.name === "activities"}
      <Activities />
    {:else if router.route.name === "products"}
      <Products />
    {:else if router.route.name === "report"}
      <Report />
    {:else if router.route.name === "offers"}
      <Offers />
    {:else if router.route.name === "offer"}
      {#key router.route.id}<OfferEditor id={router.route.id} />{/key}
    {:else if router.route.name === "projects"}
      <Projects />
    {:else if router.route.name === "project"}
      {#key router.route.id}<ProjectDetail id={router.route.id} />{/key}
    {:else if router.route.name === "settings"}
      <Settings />
    {/if}
  </main>
</div>

<ActivityDialog />
<UpdateNotice state={update} onRestart={restartApp} />

<ToastRegion toaster={toast}>
  <Toast>
    <div data-slot="stack">
      <ToastTitle />
      <ToastDescription />
    </div>
    <ToastAction data-variant="solid" />
    <ToastClose aria-label="Schließen" />
  </Toast>
</ToastRegion>

<style>
  .shell {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-gutter: stable;
  }
  main {
    max-width: 1320px;
    margin: 0 auto;
    padding: 2rem 2.5rem 4rem;
  }
</style>
