<script lang="ts">
  import {
    AlertDialog,
    AlertDialogBackdrop,
    AlertDialogClose,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogTitle,
  } from "@ui-sdk/svelte/alert-dialog"
  import { toApiError, useApi } from "../../lib/api/client"
  import type { CustomField } from "../../lib/api/generated/CustomField"
  import type { FieldUsage } from "../../lib/api/generated/FieldUsage"
  import { toast } from "../../lib/toast"

  interface Props {
    /** Nach jeder bestätigten Aktion, auch wenn sie scheiterte. */
    ondone: (ok: boolean) => void
    /** Während der bestätigte Aufruf läuft: `true`, danach `false`. */
    onbusy?: (busy: boolean) => void
  }

  const { ondone, onbusy }: Props = $props()
  const api = useApi()

  let open = $state(false)
  let ask = $state<{ title: string; text: string; details: string[]; confirm: string; run: () => Promise<void> } | null>(null)
  let answered = false

  const count = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`

  function usageText(u: FieldUsage): string {
    const parts = [
      u.records && count(u.records, "Datensatz", "Datensätzen"),
      u.templates.length && count(u.templates.length, "Vorlage", "Vorlagen"),
      u.drafts.length && count(u.drafts.length, "Entwurf", "Entwürfen"),
      u.listViews && count(u.listViews, "Listenansicht", "Listenansichten"),
    ].filter((p): p is string => !!p)
    if (!parts.length) return "Das Feld wird nirgends verwendet."
    const list = parts.length === 1 ? parts[0] : `${parts.slice(0, -1).join(", ")} und ${parts[parts.length - 1]}`
    return `Wird in ${list} verwendet.`
  }

  function show(next: NonNullable<typeof ask>) {
    ask = next
    answered = false
    open = true
  }

  async function perform(action: () => Promise<void>) {
    let ok = false
    onbusy?.(true)
    try {
      await action()
      ok = true
    } catch (e) {
      toast(toApiError(e).message)
    } finally {
      onbusy?.(false)
      ondone(ok)
    }
  }

  export async function archive(f: CustomField) {
    let usage: FieldUsage
    try {
      usage = await api.customFieldUsage(f.id)
    } catch (e) {
      toast(toApiError(e).message)
      return
    }
    show({
      title: `Feld „${f.label}“ archivieren?`,
      text: `${usageText(usage)} Archivierte Felder verschwinden aus Formularen, Listen und Filtern. Die Werte bleiben erhalten, das Feld lässt sich wiederherstellen.`,
      details: [...usage.templates, ...usage.drafts],
      confirm: "Archivieren",
      run: () => perform(async () => {
        await api.customFieldArchive(f.id)
        toast(`Feld „${f.label}“ archiviert`)
      }),
    })
  }

  export function remove(f: CustomField) {
    show({
      title: `Feld „${f.label}“ endgültig löschen?`,
      text: "Die Werte werden gelöscht. Vorher wird eine Sicherung angelegt.",
      details: [],
      confirm: "Endgültig löschen",
      run: () => perform(async () => {
        const rev = await api.customFieldDelete(f.id)
        toast(`Feld „${f.label}“ endgültig gelöscht`, {
          description: rev.backup ? `Sicherung ${rev.backup} im Ordner „backups“` : undefined,
        })
      }),
    })
  }

  function onOpenChange(next: boolean, details: { returnValue?: string }) {
    if (next || answered) return
    answered = true
    if (details.returnValue === "confirm") void ask?.run()
  }
</script>

<AlertDialog bind:open container={document.body} {onOpenChange}>
  <AlertDialogBackdrop />
  <AlertDialogContent>
    <AlertDialogTitle>{ask?.title}</AlertDialogTitle>
    <AlertDialogDescription>{ask?.text}</AlertDialogDescription>
    {#if ask?.details.length}
      <ul class="usage">
        {#each ask.details as d (d)}<li>{d}</li>{/each}
      </ul>
    {/if}
    <div class="dialog-actions">
      <AlertDialogClose>Abbrechen</AlertDialogClose>
      <AlertDialogClose value="confirm" data-variant="solid">{ask?.confirm}</AlertDialogClose>
    </div>
  </AlertDialogContent>
</AlertDialog>

<style>
  .usage {
    margin: 0.5rem 0 0;
    padding-left: 1.25rem;
  }
</style>
