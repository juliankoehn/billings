<script lang="ts">
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { toApiError } from "../../lib/api/client"

  interface Props {
    label: string
    value: string
    items: { value: string; label: string }[]
    onsave: (value: string) => Promise<unknown>
  }

  const { label, value, items, onsave }: Props = $props()
  let error = $state<string | null>(null)

  async function change(next: unknown) {
    if (typeof next !== "string" || next === value) return
    error = null
    try {
      await onsave(next)
    } catch (e) {
      const err = toApiError(e)
      error = err.issues[0]?.message ?? err.message
    }
  }
</script>

<div class="inline-field" data-invalid={error ? "" : undefined}>
  <dt>{label}</dt>
  <dd>
    <Select {value} {items} onValueChange={change}>
      <SelectTrigger aria-label={label} class="inline-select"><SelectValue /></SelectTrigger>
      <SelectContent>
        {#each items as i (i.value)}<SelectItem value={i.value}>{i.label}</SelectItem>{/each}
      </SelectContent>
    </Select>
    {#if error}<p class="field-error" role="alert">{error}</p>{/if}
  </dd>
</div>
