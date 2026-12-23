import { flushSync, getContext, setContext } from "svelte"

export type Route =
  | { name: "invoices" }
  | { name: "invoice"; id: string }
  | { name: "recurring" }
  /** `id` `null`: neue Vorlage, ggf. aus der Rechnung `invoiceId`. */
  | { name: "recurringEdit"; id: string | null; invoiceId: string | null }
  | { name: "companies" }
  | { name: "company"; id: string }
  | { name: "companyNew" }
  | { name: "contacts" }
  | { name: "contact"; id: string }
  | { name: "contactNew" }
  /** Alte Route `#/customers/<id>`: leitet je nach Art weiter. */
  | { name: "customer"; id: string }
  | { name: "activities" }
  | { name: "products" }
  | { name: "report" }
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
    case "recurring":
      if (parts[1] === "new") return { name: "recurringEdit", id: null, invoiceId: parts[2] ?? null }
      return parts[1] ? { name: "recurringEdit", id: parts[1], invoiceId: null } : { name: "recurring" }
    case "companies":
      if (parts[1] === "new") return { name: "companyNew" }
      return parts[1] ? { name: "company", id: parts[1] } : { name: "companies" }
    case "contacts":
      if (parts[1] === "new") return { name: "contactNew" }
      return parts[1] ? { name: "contact", id: parts[1] } : { name: "contacts" }
    case "customers":
      if (parts[1] === "new") return { name: "companyNew" }
      return parts[1] ? { name: "customer", id: parts[1] } : { name: "companies" }
    case "activities":
    // Notizen sind seit Migration 014 Aktivitäten; alte Links führen zur Liste.
    case "notes":
      return { name: "activities" }
    case "products":
      return { name: "products" }
    case "report":
      return { name: "report" }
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

/**
 * Fragt vor dem Verlassen der aktuellen Seite. `true`: sofort weiter. `false`: angehalten; die
 * Seite ruft `proceed` später auf, wenn der Nutzer das Verlassen bestätigt.
 */
export type LeaveGuard = (proceed: () => void) => boolean

export function createRouter() {
  const fix = () => {
    const to = canonical(window.location.hash)
    if (to) history.replaceState(history.state, "", to)
  }
  fix()
  let route = $state<Route>(parseHash(window.location.hash))
  // Hash der angezeigten Seite, um einen abgelehnten Wechsel in der Adresszeile zurückzunehmen.
  let shown = window.location.hash
  let guard: LeaveGuard | null = null
  const set = (next: Route) => {
    if (JSON.stringify(next) === JSON.stringify(route)) return
    withTransition(() => (route = next), transitionScope(route, next))
  }
  const show = (hash: string) => {
    shown = hash
    set(parseHash(hash))
  }
  const allowed = (proceed: () => void) => !guard || guard(proceed)
  const onHash = () => {
    fix()
    const to = window.location.hash
    if (JSON.stringify(parseHash(to)) === JSON.stringify(route)) {
      shown = to
      return
    }
    // Link-Klick oder Browser-Zurück: die Adresse steht schon auf dem Ziel. Wird gefragt,
    // bleibt bis zur Antwort die bisherige Seite samt Adresse stehen.
    const proceed = () => {
      history.replaceState(history.state, "", to)
      show(to)
    }
    if (allowed(proceed)) show(to)
    else history.replaceState(history.state, "", shown)
  }
  window.addEventListener("hashchange", onHash)
  return {
    get route() {
      return route
    },
    navigate(path: string) {
      const go = () => {
        window.location.hash = path
        show(path)
      }
      if (allowed(go)) go()
    },
    /** Wie `navigate`, ersetzt aber den Verlaufseintrag (Weiterleitungen); fragt nicht nach. */
    redirect(path: string) {
      history.replaceState(history.state, "", path)
      show(path)
    },
    /** Setzt eine Rückfrage vor dem Verlassen; gibt die Funktion zum Entfernen zurück. */
    block(next: LeaveGuard) {
      guard = next
      return () => {
        if (guard === next) guard = null
      }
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
