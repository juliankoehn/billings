import { render, screen, within } from "@testing-library/svelte"
import RevisionList from "./RevisionList.svelte"
import type { Revision } from "../../lib/api/generated/Revision"

test("split_revision_is_shown_as_created_by_split", () => {
  const field = { id: "f2", model: "person", label: "Branche", key: "branche", fieldType: "text", options: [] }
  const revisions: Revision[] = [
    { nr: 2, at: "2026-12-17T10:00:00Z", kind: "fieldCreated", model: "person", fieldId: "f2", before: { splitFrom: "f1" }, after: field, backup: null, undoable: false },
    { nr: 1, at: "2026-12-01T10:00:00Z", kind: "fieldCreated", model: "company", fieldId: "f1", before: null, after: { ...field, id: "f1", model: "company" }, backup: null, undoable: false },
  ]
  render(RevisionList, { props: { revisions, onundo: () => {} } })
  const [split, plain] = within(screen.getByRole("list", { name: "Verlauf" })).getAllByRole("listitem")
  expect(within(split).getByText("Feld „Branche“ angelegt (Trennung)")).toBeInTheDocument()
  expect(within(split).getByText("Kontakt")).toBeInTheDocument()
  expect(within(plain).getByText("Feld „Branche“ angelegt")).toBeInTheDocument()
  expect(within(plain).getByText("Firma")).toBeInTheDocument()
})
