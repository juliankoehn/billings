<script lang="ts">
  import { DialogClose, DialogDescription } from "@ui-sdk/svelte/dialog"

  interface Props {
    onnavigate: () => void
  }

  const { onnavigate }: Props = $props()
</script>

<DialogDescription>Lege zuerst eine Firma oder einen Kontakt an.</DialogDescription>
<div class="dialog-actions">
  <DialogClose>Schließen</DialogClose>
  <a class="button-link" href="#/contacts/new" onclick={onnavigate}>Neuer Kontakt</a>
  <a class="button-link" href="#/companies/new" onclick={onnavigate}>Neue Firma</a>
</div>
