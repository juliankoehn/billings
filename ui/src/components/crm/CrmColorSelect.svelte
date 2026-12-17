<script lang="ts">
  import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import type { CrmColor } from "../../lib/api/generated/CrmColor"
  import { CRM_COLORS } from "../custom/labels"

  interface Props {
    value: CrmColor
    label: string
    disabled?: boolean
    onchange: (color: CrmColor) => void
  }

  const { value, label, disabled = false, onchange }: Props = $props()
</script>

<Select {value} {disabled} items={CRM_COLORS} onValueChange={(v) => { if (v && v !== value) onchange(v as CrmColor) }}>
  <SelectTrigger aria-label={label} class="crm-color-trigger"><SelectValue /></SelectTrigger>
  <SelectContent>
    {#each CRM_COLORS as c (c.value)}
      <SelectItem value={c.value}><span class="crm-dot" data-crm-color={c.value} aria-hidden="true"></span> {c.label}</SelectItem>
    {/each}
  </SelectContent>
</Select>
