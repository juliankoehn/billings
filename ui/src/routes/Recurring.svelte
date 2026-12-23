<script lang="ts">
  import {
    AlertDialog,
    AlertDialogBackdrop,
    AlertDialogClose,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogTitle,
  } from "@ui-sdk/svelte/alert-dialog"
  import { Button } from "@ui-sdk/svelte/button"
  import { onMount } from "svelte"
  import { toApiError, useApi } from "../lib/api/client"
  import type { Recurring } from "../lib/api/generated/Recurring"
  import { formatDate, formatMoney } from "../lib/format"
  import { generateDue, intervalLabel } from "../lib/recurring"
  import { useRouter } from "../lib/router.svelte"
  import { toast } from "../lib/toast"

  const api = useApi()
  const router = useRouter()
  let rows = $state<Recurring[]>([])
  let loaded = $state(false)
  let removeTarget = $state<Recurring | null>(null)

  async function reload() {
    rows = await api.recurringList()
    loaded = true
  }

  onMount(() => void generateDue(api).then(reload))

  async function toggle(r: Recurring) {
    const { id, customerName: _, netTotal: __, problem: ___, ...input } = $state.snapshot(r)
    try {
      await api.recurringUpdate(id, { ...input, active: !r.active })
      await generateDue(api)
      await reload()
    } catch (e) {
      toast(toApiError(e).message)
    }
  }

  async function remove(isOpen: boolean, returnValue: unknown) {
    if (isOpen) return
    const target = removeTarget
    removeTarget = null
    if (returnValue !== "confirm" || !target) return
    try {
      await api.recurringDelete(target.id)
      toast("Vorlage gelöscht")
      await reload()
    } catch (e) {
      toast(toApiError(e).message)
    }
  }
</script>

<nav class="crumbs" aria-label="Pfad"><a href="#/invoices">Rechnungen</a> / <span>Wiederkehrend</span></nav>
<header class="page-header">
  <h1>Wiederkehrende Rechnungen</h1>
  <Button data-variant="solid" onclick={() => router.navigate("#/recurring/new")}>Neue Vorlage</Button>
</header>

<table class="data" aria-label="Vorlagen">
  <thead>
    <tr>
      <th>Vorlage</th><th>Empfänger</th><th>Intervall</th><th>Nächster Termin</th><th class="num">Netto</th><th>Status</th>
      <th><span class="sr-only">Aktionen</span></th>
    </tr>
  </thead>
  <tbody>
    {#each rows as r (r.id)}
      <tr data-paused={r.active ? undefined : ""}>
        <td><a href={`#/recurring/${r.id}`}>{r.name}</a></td>
        <td>{r.customerName}</td>
        <td>{intervalLabel(r.intervalMonths)}</td>
        <td>{r.endDate && r.nextDate > r.endDate ? "beendet" : formatDate(r.nextDate)}</td>
        <td class="num">{formatMoney(r.netTotal)}</td>
        <td>
          {r.active ? "Aktiv" : "Pausiert"}
          {#if r.problem}<span class="problem">{r.problem}</span>{/if}
        </td>
        <td class="num actions">
          <Button aria-label={`${r.name} ${r.active ? "pausieren" : "fortsetzen"}`} onclick={() => toggle(r)}>{r.active ? "Pausieren" : "Fortsetzen"}</Button>
          <Button aria-label={`${r.name} löschen`} onclick={() => (removeTarget = r)}>Löschen…</Button>
        </td>
      </tr>
    {:else}
      {#if loaded}
        <tr><td colspan="7" class="empty">Noch keine Vorlagen. Lege eine an oder übernimm eine Rechnung mit „Als Vorlage übernehmen“.</td></tr>
      {/if}
    {/each}
  </tbody>
</table>

<AlertDialog open={removeTarget !== null} onOpenChange={(o, d) => remove(o, d.returnValue)}>
  <AlertDialogBackdrop />
  <AlertDialogContent>
    <AlertDialogTitle>Vorlage „{removeTarget?.name}“ löschen?</AlertDialogTitle>
    <AlertDialogDescription>Bereits erzeugte Rechnungen bleiben erhalten.</AlertDialogDescription>
    <div class="dialog-actions">
      <AlertDialogClose>Abbrechen</AlertDialogClose>
      <AlertDialogClose value="confirm" data-variant="solid" data-agent-confirm="Löscht die Vorlage">Löschen</AlertDialogClose>
    </div>
  </AlertDialogContent>
</AlertDialog>

<style>
  .crumbs {
    font-size: 0.85rem;
    color: var(--quiet);
    margin-bottom: 0.6rem;
  }
  .crumbs a {
    color: var(--quiet);
  }
  .actions {
    white-space: nowrap;
  }
  .problem {
    display: block;
    color: var(--alert);
    font-size: 0.85rem;
  }
  tr[data-paused] {
    opacity: 0.7;
  }
</style>
