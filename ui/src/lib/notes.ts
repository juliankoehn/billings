import type { BillingsApi } from "./api/client"
import type { Note } from "./api/generated/Note"
import type { NoteLink } from "./api/generated/NoteLink"
import { nameOf, recordHref } from "./people"

export type LinkInfo = { key: string; link: NoteLink; name: string; kind: string; href: string | null }

export const linkKey = (l: NoteLink) => `${l.entity}:${l.entityId}`

/** Alle möglichen Ziele einer Notiz-Verknüpfung, nach Name. */
export async function noteTargets(api: BillingsApi): Promise<Map<string, LinkInfo>> {
  const [customers, projects] = await Promise.all([api.customersList(), api.projectsList(undefined, true)])
  const out: LinkInfo[] = [
    ...customers.map((c) => ({
      key: linkKey({ entity: "customer", entityId: c.id }),
      link: { entity: "customer" as const, entityId: c.id },
      name: nameOf(c),
      kind: c.kind === "company" ? "Firma" : "Kontakt",
      href: recordHref(c),
    })),
    ...projects.map((p) => ({
      key: linkKey({ entity: "project", entityId: p.id }),
      link: { entity: "project" as const, entityId: p.id },
      name: p.name,
      kind: "Projekt",
      href: `#/projects/${p.id}`,
    })),
  ]
  out.sort((a, b) => a.name.localeCompare(b.name, "de"))
  return new Map(out.map((l) => [l.key, l]))
}

export const describeLink = (targets: Map<string, LinkInfo>, link: NoteLink): LinkInfo =>
  targets.get(linkKey(link)) ?? { key: linkKey(link), link, name: "(gelöscht)", kind: "", href: null }

/** Titel oder, ohne Titel, der Anfang des Texts. */
export function noteLabel(n: Pick<Note, "title" | "body">): string {
  if (n.title.trim()) return n.title
  const first = n.body.trim().split(/\r?\n/)[0] ?? ""
  return first.length > 60 ? `${first.slice(0, 59)}…` : first || "Ohne Titel"
}
