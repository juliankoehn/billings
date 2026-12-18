import { flushSync, getContext, setContext } from "svelte"

export type Route =
  | { name: "invoices" }
  | { name: "invoice"; id: string }
  | { name: "companies" }
  | { name: "company"; id: string }
  | { name: "companyNew" }
  | { name: "contacts" }
  | { name: "contact"; id: string }
  | { name: "contactNew" }
  /** Alte Route `#/customers/<id>`: leitet je nach Art weiter. */
  | { name: "customer"; id: string }
  | { name: "notes" }
  | { name: "note"; id: string }
  | { name: "noteNew" }
  | { name: "products" }
  | { name: "offers" }
  | { name: "offer"; id: string }
  | { name: "projects" }
  | { name: "project"; id: string }
  /** `tab` ist der Bereich, `sub` der Pfad darunter (z. B. Modell und Feld im Datenmodell). */
  | { name: "settings"; tab?: string; sub?: string[] }

export function parseHash(hash: string): Route {
  const parts = hash.replace(/^#\/?/, "").split("/").filter(Boolean)
  switch (parts[0]) {
    case "invoices":
      return parts[1] ? { name: "invoice", id: parts[1] } : { name: "invoices" }
    case "companies":
      if (parts[1] === "new") return { name: "companyNew" }
      return parts[1] ? { name: "company", id: parts[1] } : { name: "companies" }
    case "contacts":
      if (parts[1] === "new") return { name: "contactNew" }
      return parts[1] ? { name: "contact", id: parts[1] } : { name: "contacts" }
    case "customers":
      if (parts[1] === "new") return { name: "companyNew" }
      return parts[1] ? { name: "customer", id: parts[1] } : { name: "companies" }
    case "notes":
      if (parts[1] === "new") return { name: "noteNew" }
      return parts[1] ? { name: "note", id: parts[1] } : { name: "notes" }
    case "products":
      return { name: "products" }
    case "offers":
      return parts[1] ? { name: "offer", id: parts[1] } : { name: "offers" }
    case "projects":
      return parts[1] ? { name: "project", id: parts[1] } : { name: "projects" }
    case "settings":
      if (!parts[1]) return { name: "settings" }
      return parts.length > 2 ? { name: "settings", tab: parts[1], sub: parts.slice(2) } : { name: "settings", tab: parts[1] }
    default:
      return { name: "invoices" }
  }
}

/**
 * Wechsel innerhalb derselben Hauptseite (z. B. zwischen Einstellungsseiten)
 * animiert nur den Inhaltsbereich; Kopf und Seitennavigation bleiben stehen.
 * Elemente mit `data-transition-scope` übernehmen dann den Namen `page`.
 */
export function transitionScope(from: Route, to: Route): "page" | "nested" {
  return from.name === "settings" && to.name === "settings" ? "nested" : "page"
}

function withTransition(update: () => void, scope: "page" | "nested" = "page") {
  const doc = document as Document & {
    startViewTransition?: (cb: () => void) => { finished: Promise<unknown>; ready?: Promise<unknown> }
  }
  const reduced = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches
  if (!doc.startViewTransition || reduced) {
    update()
    return
  }
  const root = document.documentElement
  if (scope === "nested") root.dataset.transition = "nested"
  else delete root.dataset.transition
  const vt = doc.startViewTransition(() => flushSync(update))
  // Ein schneller Folgeklick bricht den laufenden Übergang ab; das ist kein Fehler.
  vt.ready?.catch(() => {})
  vt.finished
    .catch(() => {})
    .finally(() => {
      if (root.dataset.transition === scope) delete root.dataset.transition
    })
}

/** Kanonischer Pfad alter Routen, die ohne Nachladen umgeschrieben werden können. */
function canonical(hash: string): string | null {
  const r = parseHash(hash)
  if (!/^#\/?customers(\/|$)/.test(hash) || r.name === "customer") return null
  return r.name === "companyNew" ? "#/companies/new" : "#/companies"
}

export function createRouter() {
  const fix = () => {
    const to = canonical(window.location.hash)
    if (to) history.replaceState(history.state, "", to)
  }
  fix()
  let route = $state<Route>(parseHash(window.location.hash))
  const set = (next: Route) => {
    if (JSON.stringify(next) === JSON.stringify(route)) return
    withTransition(() => (route = next), transitionScope(route, next))
  }
  const onHash = () => {
    fix()
    set(parseHash(window.location.hash))
  }
  window.addEventListener("hashchange", onHash)
  return {
    get route() {
      return route
    },
    navigate(path: string) {
      window.location.hash = path
      set(parseHash(path))
    },
    /** Wie `navigate`, ersetzt aber den Verlaufseintrag (Weiterleitungen). */
    redirect(path: string) {
      history.replaceState(history.state, "", path)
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
