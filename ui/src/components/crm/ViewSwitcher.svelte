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
  import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog"
  import { Field, FieldLabel } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import {
    Menu,
    MenuContent,
    MenuItem,
    MenuItemIndicator,
    MenuRadioGroup,
    MenuRadioItem,
    MenuSeparator,
    MenuTrigger,
  } from "@ui-sdk/svelte/menu"
  import { toApiError } from "../../lib/api/client"
  import type { CustomList } from "../../lib/customList.svelte"

  const { custom }: { custom: CustomList } = $props()
  const STANDARD = "standard"
  let nameOpen = $state(false)
  let mode = $state<"create" | "rename">("create")
  let name = $state("")
  let problem = $state("")
  let busy = $state(false)
  let deleteOpen = $state(false)

  const label = $derived(`${custom.currentView?.name ?? "Standard"}${custom.dirty ? " (geändert)" : ""}`)

  function openName(m: "create" | "rename") {
    mode = m
    name = m === "rename" ? (custom.currentView?.name ?? "") : ""
    problem = ""
    nameOpen = true
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault()
    if (!name.trim()) {
      problem = "Bitte einen Namen eingeben."
      return
    }
    busy = true
    try {
      if (mode === "create") await custom.saveAs(name.trim())
      else await custom.rename(name.trim())
      nameOpen = false
    } catch (err) {
      problem = toApiError(err).message
    } finally {
      busy = false
    }
  }

  async function remove(open: boolean, returnValue: unknown) {
    if (open || returnValue !== "confirm") return
    await custom.deleteCurrent()
  }
</script>

<Menu
  onAction={(action) => {
    if (action === "save") openName("create")
    else if (action === "update") void custom.saveFilters()
    else if (action === "rename") openName("rename")
    else if (action === "delete") deleteOpen = true
  }}
>
  <MenuTrigger aria-label={`Ansicht: ${label}`}>Ansicht: {label}</MenuTrigger>
  <MenuContent>
    <MenuRadioGroup value={custom.current ?? STANDARD} onValueChange={(v) => custom.selectView(v === STANDARD ? null : String(v))}>
      <MenuRadioItem value={STANDARD} closeOnSelect><MenuItemIndicator keepMounted />Standard</MenuRadioItem>
      {#each custom.views as v (v.id)}
        <MenuRadioItem value={v.id} closeOnSelect><MenuItemIndicator keepMounted />{v.name}</MenuRadioItem>
      {/each}
    </MenuRadioGroup>
    <MenuSeparator />
    <MenuItem value="save">Ansicht speichern…</MenuItem>
    {#if custom.currentView}
      {#if custom.dirty}<MenuItem value="update">Änderungen in „{custom.currentView.name}“ speichern</MenuItem>{/if}
      <MenuItem value="rename">Umbenennen…</MenuItem>
      <MenuItem value="delete">Löschen…</MenuItem>
    {/if}
  </MenuContent>
</Menu>

<Dialog bind:open={nameOpen}>
  <DialogBackdrop />
  <DialogContent class="form-dialog">
    <DialogTitle>{mode === "create" ? "Ansicht speichern" : "Ansicht umbenennen"}</DialogTitle>
    <DialogDescription>
      {mode === "create" ? "Speichert Spalten, Sortierung und Filter unter einem Namen." : "Neuer Name der Ansicht."}
    </DialogDescription>
    <form class="form" onsubmit={submit}>
      <Field>
        <FieldLabel>Name</FieldLabel>
        <Input bind:value={name} autocomplete="off" />
      </Field>
      {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
      <div class="dialog-actions">
        <DialogClose>Abbrechen</DialogClose>
        <Button type="submit" data-variant="solid" disabled={busy}>Speichern</Button>
      </div>
    </form>
  </DialogContent>
</Dialog>

<AlertDialog bind:open={deleteOpen} onOpenChange={(open, d) => remove(open, d.returnValue)}>
  <AlertDialogBackdrop />
  <AlertDialogContent>
    <AlertDialogTitle>Ansicht löschen?</AlertDialogTitle>
    <AlertDialogDescription>„{custom.currentView?.name}“ verschwindet aus der Auswahl. Die Datensätze bleiben unverändert.</AlertDialogDescription>
    <div class="dialog-actions">
      <AlertDialogClose>Abbrechen</AlertDialogClose>
      <AlertDialogClose value="confirm" data-variant="solid" data-agent-confirm="Löscht die gespeicherte Ansicht">Ansicht löschen</AlertDialogClose>
    </div>
  </AlertDialogContent>
</AlertDialog>

<style>
  .form {
    display: grid;
    gap: 0.75rem;
  }
  .problem {
    margin: 0;
    color: var(--alert);
  }
</style>
