import { createChange, createReorder, definePrimitive, type ChangeDetails, type ReorderDraft, type ReorderReason } from "@ui-sdk/core"
import { createParts } from "@ui-sdk/svelte/primitive"

type FieldOrderOptions = {
  value?: string[]
  onValueChange?: (value: string[], details: ChangeDetails<ReorderReason>) => void
  label?: (key: string) => string | undefined
  locked?: (key: string) => boolean
}

const fieldOrder = definePrimitive({
  name: "field-order",
  options: { value: "list", onValueChange: "callback", label: "value", locked: "value" },
  controlled: ["value"],
  state: (options: FieldOrderOptions) => ({
    value: options.value ?? [],
    moving: null as ReorderDraft | null,
  }),
  sync: (options) => (options.value === undefined ? {} : { value: options.value }),
  api: (context) => {
    const change = createChange(context)
    const reorder = createReorder(context, {
      slot: "item",
      key: "value",
      draft: "moving",
      set: (value, details) => change("value", value, details),
      label: (key) => context.options().label?.(key),
      disabled: ({ key }) => context.options().locked?.(key) ?? false,
      message: (m) => {
        const name = `„${m.label}“`
        if (m.type === "grab") return `${name} aufgenommen, Position ${m.position} von ${m.total}.`
        if (m.type === "move") return `${name}, Position ${m.position} von ${m.total}.`
        if (m.type === "drop") return `${name} abgelegt auf Position ${m.position} von ${m.total}.`
        return `${name} zurückgelegt.`
      },
    })
    return { reorder }
  },
  slots: (slot) => ({
    root: slot<{}, { order: string[] }>({
      state: (state, part) => ({ order: part.api.reorder.order(state) }),
    }),
    item: slot<{ value: string }>({
      props: { value: "string" },
      attrs: (state, part) => ({ "data-grabbed": part.api.reorder.dragging(state, part.key) ? "" : undefined }),
      bind: (el, part) => part.api.reorder.bind(el, part),
    }),
    handle: slot<{ value: string }>({
      props: { value: "string" },
      attrs: () => ({ "aria-hidden": "true" }),
      on: {
        pointerdown: (event, { api, props }) => api.reorder.pointerdown(event as PointerEvent, props.value),
      },
    }),
  }),
})

const { Root: FieldOrder, Item: FieldOrderItem, Handle: FieldOrderHandle } = createParts(fieldOrder, {
  root: "ul",
  item: "li",
  handle: "span",
})

export { FieldOrder, FieldOrderHandle, FieldOrderItem }

const { Root: FieldOrderRows, Item: FieldOrderRow, Handle: FieldOrderRowHandle } = createParts(fieldOrder, {
  root: "tbody",
  item: "tr",
  handle: "span",
})

export { FieldOrderRows, FieldOrderRow, FieldOrderRowHandle }
