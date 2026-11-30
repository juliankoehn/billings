<script lang="ts">
  import { Field, FieldDescription, FieldError, FieldLabel } from "@ui-sdk/svelte/field"
  import { Input } from "@ui-sdk/svelte/input"
  import { Textarea } from "@ui-sdk/svelte/textarea"

  interface Props {
    label: string
    value: string
    error?: string
    description?: string
    multiline?: boolean
    disabled?: boolean
    placeholder?: string
    autocomplete?: import("svelte/elements").FullAutoFill
    inputmode?: "text" | "decimal" | "numeric" | "email" | "tel" | "url"
    class?: string
    onchange?: () => void
  }

  let {
    label,
    value = $bindable(),
    error,
    description,
    multiline = false,
    disabled = false,
    placeholder,
    autocomplete = "off",
    inputmode,
    class: className,
    onchange,
  }: Props = $props()
</script>

<Field invalid={error ? true : undefined} class={className}>
  <FieldLabel>{label}</FieldLabel>
  {#if multiline}
    <Textarea bind:value {disabled} {placeholder} oninput={onchange} />
  {:else}
    <Input bind:value {disabled} {placeholder} {autocomplete} {inputmode} oninput={onchange} />
  {/if}
  {#if description}<FieldDescription>{description}</FieldDescription>{/if}
  {#if error}<FieldError match>{error}</FieldError>{/if}
</Field>
