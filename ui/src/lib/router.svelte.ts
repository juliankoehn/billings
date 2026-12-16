import { flushSync, getContext, setContext } from "svelte"

export type Route =
  | { name: "invoices" }
  | { name: "invoice"; id: string }
  | { name: "customers" }
  | { name: "customer"; id: string }
  | { name: "customerNew" }
  | { name: "products" }
  | { name: "offers" }
  | { name: "offer"; id: string }
  | { name: "projects" }
  | { name: "project"; id: string }
  | { name: "settings"; tab?: string }

export function parseHash(hash: string): Route {
  const parts = hash.replace(/^#\/?/, "").split("/").filter(Boolean)
  switch (parts[0]) {
    case "invoices":
      return parts[1] ? { name: "invoice", id: parts[1] } : { name: "invoices" }
    case "customers":
      if (parts[1] === "new") return { name: "customerNew" }
      return parts[1] ? { name: "customer", id: parts[1] } : { name: "customers" }
    case "products":
      return { name: "products" }
    case "offers":
      return parts[1] ? { name: "offer", id: parts[1] } : { name: "offers" }
    case "projects":
      return parts[1] ? { name: "project", id: parts[1] } : { name: "projects" }
    case "settings":
      return parts[1] ? { name: "settings", tab: parts[1] } : { name: "settings" }
    default:
      return { name: "invoices" }
  }
}

function withTransition(update: () => void) {
  const doc = document as Document & { startViewTransition?: (cb: () => void) => unknown }
  const reduced = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches
  if (!doc.startViewTransition || reduced) {
    update()
    return
  }
  doc.startViewTransition(() => flushSync(update))
}

export function createRouter() {
  let route = $state<Route>(parseHash(window.location.hash))
  const set = (next: Route) => {
    if (JSON.stringify(next) === JSON.stringify(route)) return
    withTransition(() => (route = next))
  }
  const onHash = () => set(parseHash(window.location.hash))
  window.addEventListener("hashchange", onHash)
  return {
    get route() {
      return route
    },
    navigate(path: string) {
      window.location.hash = path
      set(parseHash(path))
    },
    destroy() {
      window.removeEventListener("hashchange", onHash)
    },
  }
}

export type Router = ReturnType<typeof createRouter>


const routerKey = Symbol("router")

export function setRouter(router: Router) {
  setContext(routerKey, router)
}

export function useRouter(): Router {
  return getContext<Router>(routerKey)
}
