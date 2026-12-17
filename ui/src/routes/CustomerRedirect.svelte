<script lang="ts">
  import { onMount } from "svelte"
  import { useApi } from "../lib/api/client"
  import { recordHref } from "../lib/people"
  import { useRouter } from "../lib/router.svelte"

  interface Props {
    id: string
  }

  const { id }: Props = $props()
  const api = useApi()
  const router = useRouter()

  onMount(() => {
    api.customersGet(id).then(
      (c) => router.redirect(recordHref(c)),
      () => router.redirect("#/companies"),
    )
  })
</script>
