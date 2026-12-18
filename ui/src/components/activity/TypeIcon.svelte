<script lang="ts">
  import type { ActivityType } from "../../lib/api/generated/ActivityType"
  import { iconFor } from "./icons"

  interface Props {
    type: Pick<ActivityType, "icon" | "color"> | null
    size?: number
  }

  const { type, size = 16 }: Props = $props()
  const Icon = $derived(iconFor(type?.icon ?? ""))
</script>

<span class="type-icon" data-crm-color={type?.color ?? "gray"} aria-hidden="true"><Icon {size} /></span>

<style>
  .type-icon {
    display: inline-grid;
    place-items: center;
    color: var(--crm-color);
    flex: none;
  }
</style>
