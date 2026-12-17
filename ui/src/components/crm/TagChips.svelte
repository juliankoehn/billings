<script lang="ts">
  import type { Tag } from "../../lib/api/generated/Tag"

  const { tags }: { tags: Tag[] } = $props()
</script>

{#if tags.length}
  <ul class="tag-chips" aria-label="Tags">
    {#each tags as t (t.id)}
      <li><span class="crm-dot" data-crm-color={t.color} aria-hidden="true"></span>{t.label}</li>
    {/each}
  </ul>
{/if}

<style>
  .tag-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .tag-chips li {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    padding: 0.05rem 0.5rem;
    border: 1px solid var(--rule-soft);
    border-radius: 999px;
    font-size: 0.8rem;
    white-space: nowrap;
  }
</style>
