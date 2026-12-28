# Kontakte bei mehreren Firmen – Plan

**Spec:** [2026-12-28-contact-companies-design.md](../specs/2026-12-28-contact-companies-design.md). Umsetzung nativ, test-first, cargo mit `-j 4`.

1. **Core, Zuordnung:** Migration 019 (`contact_companies`, Sicht `contact_memberships`), `CompanyLink`, `Customer.other_companies`, `services/contact_company.rs` mit `add_company`, `update_company_link`, `remove_company`; Nachrücken in `update`, `set_company`, `delete`; Protokoll. Tests: `tests/contact_companies.rs`.
2. **Core, Verwendung:** `belongs_to`, `document_buyer`, `attention_values`, `contacts_of`, Projekte, Aktivitäten, Verlauf, Kennzahlen.
3. **Anbindung:** drei Commands, `client.ts`, `tauri.ts`, `fake.ts`.
4. **Oberfläche:** Karte „Firmen“ am Kontakt, `ContactAdder` ergänzt, Empfänger-Auswahl je Firma, Kontaktliste, Texte.
5. **Doku, Review, PR.**

**Review Focus:** Nachrücken bei Adressbuch-Kontakten; Entwürfe anderer Firmen bleiben unberührt; E-Mail je Firma im Versand; Dialog-Speichern ohne Kenntnis der weiteren Firmen; Löschen einer Firma mit beiden Arten von Zuordnungen.
