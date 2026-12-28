import { getContext, setContext } from "svelte"
import type { BillingsApi } from "./api/client"
import type { Activity } from "./api/generated/Activity"
import type { ActivityLink } from "./api/generated/ActivityLink"
import type { ActivityType } from "./api/generated/ActivityType"
import { formatDate } from "./format"
import { toast } from "./toast"
import { companyIdsOf } from "./people"

export const MINUTE = 60_000

export const REMINDERS: { value: string; label: string; minutes: number | null }[] = [
  { value: "none", label: "Keine", minutes: null },
  { value: "0", label: "Zur Fälligkeit", minutes: 0 },
  { value: "15", label: "15 Min. vorher", minutes: 15 },
  { value: "60", label: "1 Std. vorher", minutes: 60 },
  { value: "1440", label: "1 Tag vorher", minutes: 1440 },
]

export const DURATIONS: { value: string; label: string; minutes: number | null }[] = [
  { value: "none", label: "Keine", minutes: null },
  { value: "15", label: "15 Min.", minutes: 15 },
  { value: "30", label: "30 Min.", minutes: 30 },
  { value: "45", label: "45 Min.", minutes: 45 },
  { value: "60", label: "1 Std.", minutes: 60 },
  { value: "90", label: "1,5 Std.", minutes: 90 },
  { value: "120", label: "2 Std.", minutes: 120 },
]

/** Vorbelegung für eine neue Aktivität (Kontext der aufrufenden Seite). */
export type ActivityPreset = {
  typeId?: string
  subject?: string
  dueDate?: string
  dueTime?: string | null
  links?: ActivityLink[]
}

export type DialogRequest = { activity: Activity | null; preset: ActivityPreset }

export const dueLabel = (a: Pick<Activity, "dueDate" | "dueTime">) => `${formatDate(a.dueDate)}${a.dueTime ? `, ${a.dueTime}` : ""}`

/** Wählbare Typen; ein archivierter bleibt nur für die Aktivität stehen, die ihn schon hat. */
export const selectableTypes = (types: ActivityType[], keep: string | null = null) =>
  types.filter((t) => !t.archived || t.id === keep)

/** Schlüssel einer angezeigten Erinnerung; ändert sich mit Fälligkeit und Vorlauf. */
const reminderKey = (a: Activity) => `${a.id}|${a.dueDate}|${a.dueTime ?? ""}|${a.remindOffsetMinutes ?? ""}`

/**
 * Gemeinsamer Stand der Aktivitäten: Zähler überfälliger, Typen, ein globaler Dialog und die
 * minütliche Runde aus Zähler, Erinnerungen und dem Minutentakt, an dem Listen neu laden.
 */
export function createActivityCenter(api: BillingsApi) {
  let overdue = $state(0)
  let version = $state(0)
  let minute = $state(0)
  /** In dieser Sitzung angezeigt, falls das Markieren scheitert. */
  const shown = new Set<string>()
  let warned = false
  let types = $state<ActivityType[]>([])
  let request = $state<DialogRequest | null>(null)
  let timer: ReturnType<typeof setInterval> | undefined
  let reminding = false

  async function refreshCounts() {
    try {
      overdue = (await api.activitiesCounts()).overdue
    } catch {
      // Der Zähler ist eine Zugabe; ein Fehler darf die Seite nicht stören.
    }
  }

  async function loadTypes() {
    types = await api.activityTypesList()
    return types
  }

  const typeOf = (id: string) => types.find((t) => t.id === id) ?? null

  /** Zeigt eine Benachrichtigung; ein Fehler wird nur einmal je Sitzung gemeldet. */
  async function notify(title: string, body: string) {
    try {
      await api.notificationShow(title, body)
    } catch (e) {
      if (!warned) console.warn("Benachrichtigung nicht möglich", e)
      warned = true
    }
  }

  async function markReminded(a: Activity) {
    try {
      await api.activitiesMarkReminded(a.id)
    } catch {
      // Bleibt im Speicher als angezeigt; die nächste Runde versucht das Markieren erneut.
    }
  }

  async function remind() {
    if (reminding) return
    reminding = true
    try {
      const due = await api.activitiesDueReminders()
      if (due.skippedStale > 0) {
        const n = due.skippedStale
        await notify("Verpasste Erinnerungen", n === 1 ? "1 verpasste Erinnerung" : `${n} verpasste Erinnerungen`)
      }
      if (due.reminders.length && !types.length) await loadTypes().catch(() => [])
      for (const a of due.reminders) {
        const key = reminderKey(a)
        if (!shown.has(key)) {
          const name = typeOf(a.typeId)?.name
          const subject = name && name !== a.subject ? `${name}: ${a.subject}` : a.subject
          // Auch wenn die Anzeige scheitert, wird markiert: sonst käme sie jede Minute wieder.
          await notify("Aktivität fällig", `${subject} – ${a.dueTime ?? formatDate(a.dueDate)}`)
          shown.add(key)
        }
        await markReminded(a)
      }
    } catch {
      // Abruf gescheitert: die nächste Runde versucht es erneut.
    } finally {
      reminding = false
    }
  }

  async function tick() {
    await refreshCounts()
    minute++
    await remind()
  }

  function changed() {
    version++
    void refreshCounts()
  }

  function openNew(preset: ActivityPreset = {}) {
    request = { activity: null, preset }
  }

  function openEdit(activity: Activity) {
    request = { activity, preset: {} }
  }

  function followUp(a: Activity) {
    if (!a.links.some((l) => l.entity === "customer")) return
    toast("Aktivität erledigt", {
      description: "Folgeaktivität planen?",
      action: { label: "Folgeaktivität planen", onAction: () => openNew({ links: a.links }) },
    })
  }

  async function setDone(a: Activity, done: boolean) {
    const saved = await api.activitiesSetDone(a.id, done)
    changed()
    if (done) followUp(saved)
    return saved
  }

  return {
    get overdue() {
      return overdue
    },
    /** Zählt Änderungen, damit Listen neu laden. */
    get version() {
      return version
    },
    /** Minutentakt (gleiche Runde wie der Zähler), damit Listen „jetzt“ neu auswerten. */
    get minute() {
      return minute
    },
    get types() {
      return types
    },
    get request() {
      return request
    },
    closeDialog() {
      request = null
    },
    typeOf,
    loadTypes,
    refreshCounts,
    remind,
    changed,
    openNew,
    openEdit,
    followUp,
    setDone,
    start() {
      void loadTypes().catch(() => {})
      void tick()
      clearInterval(timer)
      timer = setInterval(() => void tick(), MINUTE)
    },
    destroy() {
      clearInterval(timer)
    },
  }
}

export type ActivityCenter = ReturnType<typeof createActivityCenter>

const key = Symbol("activities")

export function setActivities(center: ActivityCenter) {
  setContext(key, center)
}

export function useActivities(): ActivityCenter {
  return getContext<ActivityCenter>(key)
}

export type LinkTargetInfo = { key: string; link: ActivityLink; label: string; href: string }

export const linkKey = (l: ActivityLink) => `${l.entity}:${l.entityId}`

/** Firmen, Kontakte und Projekte als mögliche Verknüpfungen, mit Namen und Link. */
export async function loadLinkTargets(api: BillingsApi): Promise<LinkTargetInfo[]> {
  const [customers, projects] = await Promise.all([api.customersListFiltered({ billableOnly: false }), api.projectsList(undefined, true)])
  const companies = new Map(customers.filter((c) => c.kind === "company").map((c) => [c.id, c.companyName]))
  return [
    ...customers.map((c): LinkTargetInfo => {
      const link: ActivityLink = { entity: "customer", entityId: c.id }
      if (c.kind === "company") return { key: linkKey(link), link, label: c.companyName, href: `#/companies/${c.id}` }
      const at = companyIdsOf(c).flatMap((id) => companies.get(id) ?? []).join(", ")
      return { key: linkKey(link), link, label: at ? `${c.contactName} (${at})` : c.contactName, href: `#/contacts/${c.id}` }
    }),
    ...projects.map((p): LinkTargetInfo => {
      const link: ActivityLink = { entity: "project", entityId: p.id }
      return { key: linkKey(link), link, label: `Projekt ${p.name}`, href: `#/projects/${p.id}` }
    }),
  ]
}
