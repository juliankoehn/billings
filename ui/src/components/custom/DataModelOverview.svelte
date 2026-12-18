<script lang="ts">
  import { toApiError, useApi } from "../../lib/api/client"
  import type { CustomModel } from "../../lib/api/generated/CustomModel"
  import { useRouter } from "../../lib/router.svelte"
  import { toast } from "../../lib/toast"
  import { MODELS } from "./labels"

  const api = useApi()
  const router = useRouter()
  let counts = $state<Partial<Record<CustomModel, number>>>({})

  $effect(() => {
    for (const m of MODELS) {
      api
        .customFields(m.value)
        .then((list) => (counts[m.value] = list.filter((f) => f.status !== "archived").length))
        .catch((e) => toast(toApiError(e).message))
    }
  })

  const href = (m: CustomModel) => `#/settings/datamodel/${m}`
</script>

<section class="datamodel" aria-labelledby="datamodel-heading">
  <h2 id="datamodel-heading" class="section-title">Datenmodell</h2>
  <p class="muted intro">Eigene Felder erweitern die Modelle. Jede Änderung landet im Verlauf des Modells.</p>
  <table class="data models" aria-label="Modelle">
    <thead>
      <tr><th>Name</th><th class="num">Felder</th><th>Art</th></tr>
    </thead>
    <tbody>
      {#each MODELS as m (m.value)}
        <tr class="link-row" onclick={(e) => { if (!(e.target as HTMLElement).closest("a")) router.navigate(href(m.value)) }}>
          <td><a href={href(m.value)}>{m.label}</a></td>
          <td class="num">{counts[m.value] ?? "–"}</td>
          <td class="muted">Standard</td>
        </tr>
      {/each}
    </tbody>
  </table>
</section>

<style>
  .intro {
    margin: 0.25rem 0 1rem;
  }
  .models {
    max-width: 40rem;
  }
  .link-row {
    cursor: pointer;
  }
</style>
