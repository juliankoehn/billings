import type { CrmColor } from "../../lib/api/generated/CrmColor"
import type { CustomField } from "../../lib/api/generated/CustomField"
import type { CustomModel } from "../../lib/api/generated/CustomModel"
import type { FieldType } from "../../lib/api/generated/FieldType"
import type { Revision } from "../../lib/api/generated/Revision"

export const MODELS: { value: CustomModel; label: string }[] = [
  { value: "company", label: "Firma" },
  { value: "person", label: "Kontakt" },
  { value: "activity", label: "Aktivität" },
  { value: "project", label: "Projekt" },
  { value: "offer", label: "Angebot" },
  { value: "invoice", label: "Rechnung" },
  { value: "article", label: "Artikel" },
]

/** Ziele eines Verknüpfungsfelds; Firmen und Kontakte als gemeinsame Sicht. */
export const LINK_TARGETS: { value: CustomModel; label: string }[] = [
  { value: "customer", label: "Firma / Kontakt" },
  { value: "article", label: "Artikel" },
  { value: "project", label: "Projekt" },
  { value: "offer", label: "Angebot" },
  { value: "invoice", label: "Rechnung" },
]

export const modelLabel = (m: CustomModel) =>
  MODELS.find((x) => x.value === m)?.label ?? LINK_TARGETS.find((x) => x.value === m)?.label ?? m

export const CRM_COLORS: { value: CrmColor; label: string }[] = [
  { value: "gray", label: "Grau" },
  { value: "red", label: "Rot" },
  { value: "orange", label: "Orange" },
  { value: "yellow", label: "Gelb" },
  { value: "green", label: "Grün" },
  { value: "teal", label: "Türkis" },
  { value: "blue", label: "Blau" },
  { value: "purple", label: "Lila" },
]

export const TYPE_LABEL: Record<FieldType, string> = {
  text: "Text",
  longText: "Langer Text",
  number: "Zahl",
  amount: "Betrag",
  date: "Datum",
  boolean: "Ja/Nein",
  select: "Auswahl",
  multiSelect: "Mehrfachauswahl",
  email: "E-Mail",
  phone: "Telefon",
  url: "Link",
  link: "Verknüpfung",
  unsupported: "Nicht unterstützt",
}

export const TYPES = (Object.keys(TYPE_LABEL) as FieldType[]).filter((t) => t !== "unsupported")

// Nur Vorschau wie `derive_key` im Core: ohne eigene Eingabe wird `key: null` gesendet und der Core leitet ab.
export function suggestKey(label: string): string {
  let s = ""
  for (const c of label.toLowerCase()) {
    const m = c === "ä" ? "ae" : c === "ö" ? "oe" : c === "ü" ? "ue" : c === "ß" ? "ss" : /[a-z0-9]/.test(c) ? c : null
    if (m) s += m
    else if (!s.endsWith("_")) s += "_"
  }
  let key = s.replace(/^_+|_+$/g, "")
  if (!key) return ""
  if (!/^[a-z]/.test(key)) key = `f_${key}`
  return key.slice(0, 40).replace(/_+$/, "")
}

export function describeRevision(r: Revision): string {
  const before = r.before as CustomField | null
  const after = r.after as CustomField | null
  const name = `„${(after ?? before)?.label ?? "?"}“`
  switch (r.kind) {
    case "fieldCreated":
      return (r.before as { splitFrom?: string } | null)?.splitFrom ? `Feld ${name} angelegt (Trennung)` : `Feld ${name} angelegt`
    case "fieldRenamed":
      return before && after && before.label !== after.label
        ? `Feld „${before.label}“ in „${after.label}“ umbenannt`
        : `Schlüssel von Feld ${name} geändert`
    case "fieldChanged":
      return `Feld ${name} geändert`
    case "optionsChanged":
      return `Optionen von Feld ${name} geändert`
    case "fieldReordered":
      return "Felder umsortiert"
    case "fieldArchived":
      return `Feld ${name} archiviert`
    case "fieldRestored":
      return `Feld ${name} wiederhergestellt`
    case "fieldDeleted":
      return `Feld ${name} endgültig gelöscht`
    case "fieldTypeChanged":
      return before && after
        ? `Typ von Feld ${name} geändert: ${TYPE_LABEL[before.fieldType]} → ${TYPE_LABEL[after.fieldType]}`
        : `Typ von Feld ${name} geändert`
  }
}

export function formatTimestamp(iso: string): string {
  const d = new Date(iso)
  if (Number.isNaN(d.getTime())) return iso
  const pad = (n: number) => String(n).padStart(2, "0")
  return `${pad(d.getDate())}.${pad(d.getMonth() + 1)}.${d.getFullYear()}, ${pad(d.getHours())}:${pad(d.getMinutes())}`
}
