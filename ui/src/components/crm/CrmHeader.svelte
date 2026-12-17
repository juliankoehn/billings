<script lang="ts">
  import { onMount } from "svelte"
  import { toApiError, useApi } from "../../lib/api/client"
  import type { CrmStatus } from "../../lib/api/generated/CrmStatus"
  import type { Customer } from "../../lib/api/generated/Customer"
  import type { Tag } from "../../lib/api/generated/Tag"
  import { inputOf } from "../../lib/crm"
  import StatusPicker from "./StatusPicker.svelte"
  import TagPicker from "./TagPicker.svelte"

  interface Props {
    record: Customer
    onchanged: (record: Customer) => void
  }

  const { record, onchanged }: Props = $props()
  const api = useApi()
  let statuses = $state<CrmStatus[]>([])
  let tags = $state<Tag[]>([])
  let error = $state<string | null>(null)

  onMount(async () => {
    const [s, t] = await Promise.all([api.crmStatuses(record.kind), api.tagsList()])
    statuses = s
    tags = t
  })

  async function run(action: () => Promise<Customer>) {
    error = null
    try {
      onchanged(await action())
    } catch (e) {
      error = toApiError(e).message
    }
  }

  const setStatus = (statusId: string) => run(() => api.customersUpdate(record.id, { ...inputOf(record), statusId }))
  const setTags = (tagIds: string[]) => run(() => api.customersSetTags(record.id, tagIds))

  async function createTag(label: string, color: Tag["color"]) {
    error = null
    try {
      const tag = await api.tagCreate(label, color)
      tags = [...tags, tag]
      return tag
    } catch (e) {
      error = toApiError(e).message
      throw e
    }
  }
</script>

<div class="crm-header">
  <StatusPicker {statuses} value={record.statusId} onchange={setStatus} />
  <TagPicker {tags} value={record.tagIds} onchange={setTags} oncreate={createTag} />
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</div>

<style>
  .crm-header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.6rem 1rem;
    margin: 0.5rem 0 0.9rem;
  }
  .error {
    flex-basis: 100%;
    margin: 0;
    color: var(--alert);
  }
</style>
