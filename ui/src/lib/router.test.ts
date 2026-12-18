import { afterEach, expect, test, vi } from "vitest"
import { createRouter, parseHash, transitionScope } from "./router.svelte"

afterEach(() => {
  delete (document as unknown as { startViewTransition?: unknown }).startViewTransition
  delete document.documentElement.dataset.transition
  window.location.hash = ""
})

test("transition scope is nested only between settings pages", () => {
  expect(transitionScope({ name: "settings", tab: "company" }, { name: "settings", tab: "tax" })).toBe("nested")
  expect(transitionScope({ name: "invoices" }, { name: "settings", tab: "tax" })).toBe("page")
  expect(transitionScope({ name: "settings", tab: "tax" }, { name: "projects" })).toBe("page")
})

test("navigating between settings pages marks the transition as nested", async () => {
  const seen: (string | undefined)[] = []
  let finish!: () => void
  ;(document as unknown as { startViewTransition: unknown }).startViewTransition = vi.fn((cb: () => void) => {
    seen.push(document.documentElement.dataset.transition)
    cb()
    return { finished: new Promise<void>((r) => (finish = r)) }
  })
  window.location.hash = "#/settings/company"
  const router = createRouter()
  router.navigate("#/settings/tax")
  window.dispatchEvent(new HashChangeEvent("hashchange"))
  router.navigate("#/invoices")
  window.dispatchEvent(new HashChangeEvent("hashchange"))
  expect(seen).toContain("nested")
  expect(seen.at(-1)).toBeUndefined()
  finish()
  await Promise.resolve()
})

test("old note routes lead to the activities", () => {
  expect(parseHash("#/activities")).toEqual({ name: "activities" })
  expect(parseHash("#/notes")).toEqual({ name: "activities" })
  expect(parseHash("#/notes/new")).toEqual({ name: "activities" })
  expect(parseHash("#/notes/abc")).toEqual({ name: "activities" })
})
