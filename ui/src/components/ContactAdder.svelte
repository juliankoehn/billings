<script lang="ts">
  import { PlusIcon } from "@lucide/svelte"
  import {
    Combobox,
    ComboboxContent,
    ComboboxCreate,
    ComboboxEmpty,
    ComboboxInput,
    ComboboxItem,
    ComboboxList,
  } from "@ui-sdk/svelte/combobox"
  import { toApiError, useApi } from "../lib/api/client"
  import type { Customer } from "../lib/api/generated/Customer"
  import { companyIdsOf, nameOf } from "../lib/people"
  import { toast } from "../lib/toast"

  interface Props {
    companyId: string
    /** Ändert sich, wenn Kontakte dazugekommen sind; lädt die Auswahl neu. */
    version?: number
    /** Öffnet das Anlegen eines Kontakts mit dem getippten Namen. */
    oncreate: (name: string) => void
    onadded: () => void
  }

  const { companyId, version = 0, oncreate, onadded }: Props = $props()
  const api = useApi()
  let people = $state<Customer[]>([])
  let companies = $state<Map<string, string>>(new Map())
  let query = $state("")
  let value = $state<string | null>(null)

  $effect(() => {
    void version
    void Promise.all([
      api.customersListFiltered({ kind: "person", billableOnly: false }),
      api.customersListFiltered({ kind: "company", billableOnly: false }),
    ]).then(([p, c]) => {
      people = p.filter((x) => !companyIdsOf(x).includes(companyId))
      companies = new Map(c.map((x) => [x.id, x.companyName]))
    })
  })

  const items = $derived(
    people.map((p) => {
      const other = companyIdsOf(p).flatMap((id) => companies.get(id) ?? []).join(", ")
      return { value: p.id, label: other ? `${nameOf(p)} · ${other}` : nameOf(p) }
    }),
  )

  async function add(id: string | null) {
    if (!id) return
    try {
      await api.customersAddCompany(id, companyId)
    } catch (e) {
      toast(toApiError(e).message)
      return
    } finally {
      value = null
      query = ""
    }
    toast("Kontakt zugeordnet")
    onadded()
  }
</script>

<Combobox {value} onValueChange={(v) => void add(v as string | null)} bind:query {items} autoHighlight>
  <ComboboxInput aria-label="Kontakt hinzufügen" placeholder="Kontakt hinzufügen…" />
  <ComboboxContent>
    <ComboboxEmpty>Kein Kontakt gefunden.</ComboboxEmpty>
    <ComboboxList>
      {#each items as p (p.value)}<ComboboxItem value={p.value} label={p.label}>{p.label}</ComboboxItem>{/each}
      <ComboboxCreate minLength={1} onCreate={(name: string) => oncreate(name.trim())}>
        {#snippet children(state)}
          <PlusIcon aria-hidden="true" /> Kontakt „{state.query}“ anlegen
        {/snippet}
      </ComboboxCreate>
    </ComboboxList>
  </ComboboxContent>
</Combobox>
