---
version: 1
slug: "src-app-svelte"
primary_target: "src/App.svelte"
related_targets: []
---

# Surface brief: Billings app shell (all screens)

Scope: the whole desktop app UI (Rechnungen, Rechnungseditor, Kunden, Kundenformular, Produkte, Einstellungen). Mode: operate.
Audience/job: Julian, freelancer, several times a week: check open/overdue money, duplicate and issue invoices, tick payments.
Constraints: top navigation (user decision), not colourful, not generic SaaS; ui-sdk components; German UI; offline desktop (fonts bundled).

## Direction contract

THESIS: Issuing an invoice is a registered dispatch: once numbered it is logged and sealed. Refuses the category default of white cards, KPI tiles and pastel status pills.
OWN-WORLD: Post-counter yellow #FFCC00 only as the top band and the active mark; ink #141414 on a neutral #F7F7F4 ground, white panels framed by 1.5px ink rules; red #C8102E only for overdue/errors. Barlow (UI) + Barlow Semi Condensed (figures, labels), tabular numerals everywhere money appears.
STORY: The user sees at once how much money is open and overdue, finds the invoice by its label, duplicates or issues it, and trusts that a labelled invoice cannot change.
FIRST VIEWPORT: 64px yellow band: R-mark wordmark left, nav tabs (Rechnungen, Kunden, Produkte, Einstellungen) with ink underline on the active tab, black "Neue Rechnung" button right. Below: one framed receipt strip (Offen large, Überfällig in red, Bezahlt im Monat, Entwürfe), then filter segments and the ruled invoice table; numbers as R labels, drafts as dashed empty labels.
SIGNATURE: the R label: issued invoice numbers rendered as a registered-mail sticker (ink R box + number), dashed when still a draft, red when overdue; repeated at list size and large on the editor header. Raises: fixed tabular columns ranked by due date; colour quarantined to band, labels and overdue; overdue row holds red until paid; the open-amount strip dominates.
FORM: assigned candidate 7 of 7 (Einschreiben / registered mail receipt). seed:b445616a3f5a44f8
