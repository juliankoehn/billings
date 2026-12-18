<script lang="ts">
  import { Select, SelectContent, SelectGroup, SelectGroupLabel, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/svelte/select"
  import { useRouter } from "../../lib/router.svelte"
  import { SETTINGS_GROUPS, SETTINGS_SECTIONS } from "./sections"

  interface Props {
    current: string
  }

  const { current }: Props = $props()
  const router = useRouter()
  const items = SETTINGS_SECTIONS.map((s) => ({ value: s.id, label: s.label }))

  function follow(event: MouseEvent, id: string) {
    if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return
    event.preventDefault()
    router.navigate(`#/settings/${id}`)
  }
</script>

<nav aria-label="Einstellungen" class="settings-nav">
  {#each SETTINGS_GROUPS as g (g.label)}
    {@const id = `settings-group-${g.label.toLowerCase()}`}
    <p class="group" {id}>{g.label}</p>
    <ul aria-labelledby={id}>
      {#each g.sections as s (s.id)}
        <li>
          <a href={`#/settings/${s.id}`} aria-current={s.id === current ? "page" : undefined} onclick={(e) => follow(e, s.id)}>{s.label}</a>
        </li>
      {/each}
    </ul>
  {/each}
</nav>

<div class="settings-select">
  <Select value={current} {items} onValueChange={(v) => { if (v && v !== current) router.navigate(`#/settings/${v}`) }}>
    <SelectTrigger aria-label="Bereich"><SelectValue /></SelectTrigger>
    <SelectContent>
      {#each SETTINGS_GROUPS as g (g.label)}
        <SelectGroup>
          <SelectGroupLabel>{g.label}</SelectGroupLabel>
          {#each g.sections as s (s.id)}<SelectItem value={s.id}>{s.label}</SelectItem>{/each}
        </SelectGroup>
      {/each}
    </SelectContent>
  </Select>
</div>

<style>
  .settings-nav {
    display: grid;
    align-content: start;
    gap: 0.15rem;
    position: sticky;
    top: 0;
  }
  .group {
    margin: 1rem 0 0.25rem;
    padding-inline: 0.6rem;
    font-size: 0.75rem;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--quiet);
  }
  .group:first-child {
    margin-top: 0;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 1px;
  }
  a {
    display: block;
    padding: 0.35rem 0.6rem;
    border-radius: 4px;
    color: inherit;
    text-decoration: none;
  }
  a:hover {
    background: var(--rule-soft);
  }
  a[aria-current="page"] {
    background: var(--rule-soft);
    font-weight: 600;
  }
  a:focus-visible {
    outline: 2px solid var(--ui-ring, currentColor);
    outline-offset: -2px;
  }
  .settings-select {
    display: none;
  }
  @media (width < 760px) {
    .settings-nav {
      display: none;
    }
    .settings-select {
      display: block;
      margin-bottom: 1rem;
    }
  }
</style>
