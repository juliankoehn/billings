export type SettingsSection = { id: string; label: string }

export const SETTINGS_GROUPS: { label: string; sections: SettingsSection[] }[] = [
  {
    label: "Allgemein",
    sections: [
      { id: "company", label: "Unternehmen" },
      { id: "payment", label: "Zahlung" },
      { id: "tax", label: "Steuer" },
    ],
  },
  {
    label: "Dokumente",
    sections: [
      { id: "invoice", label: "Rechnungen" },
      { id: "offers", label: "Angebote" },
      { id: "mail", label: "E-Mail-Versand" },
      { id: "numbers", label: "Nummernkreise" },
      { id: "design", label: "Design" },
    ],
  },
  {
    label: "CRM",
    sections: [
      { id: "datamodel", label: "Datenmodell" },
      { id: "tags", label: "Tags" },
      { id: "activity-types", label: "Aktivitätstypen" },
    ],
  },
  {
    label: "System",
    sections: [
      { id: "data", label: "Daten" },
      { id: "integrations", label: "Integrationen" },
      { id: "info", label: "Info" },
    ],
  },
]

export const SETTINGS_SECTIONS = SETTINGS_GROUPS.flatMap((g) => g.sections)

export const sectionOf = (id: string | undefined): SettingsSection =>
  SETTINGS_SECTIONS.find((s) => s.id === id) ?? SETTINGS_SECTIONS[0]
