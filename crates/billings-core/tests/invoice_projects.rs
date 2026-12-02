mod common;

use billings_core::error::CoreError;
use billings_core::model::project::{ProjectInput, ProjectStatus};
use common::*;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn project(t: &TestCore, customer_id: Uuid, name: &str) -> Uuid {
    t.core
        .projects()
        .create(ProjectInput {
            customer_id,
            name: name.into(),
            ..Default::default()
        })
        .unwrap()
        .id
}

fn one_line() -> Vec<billings_core::model::invoice::LineInput> {
    vec![line("Entwicklung", dec!(1), dec!(1000), dec!(19))]
}

fn messages(err: CoreError) -> Vec<(String, String)> {
    match err {
        CoreError::Validation(i) => i.into_iter().map(|i| (i.field, i.message)).collect(),
        other => panic!("expected validation, got {other:?}"),
    }
}

#[test]
fn draft_gets_project() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap();
    let p = project(&t, c.id, "Relaunch");
    let inv = draft_with(&t, c.id, Some(p), one_line());
    assert_eq!(inv.project_id, Some(p));
    assert_eq!(inv.project_name.as_deref(), Some("Relaunch"));
}

#[test]
fn project_of_other_customer_rejected() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap();
    let other = t.core.customers().create(customer_input("Andere")).unwrap();
    let p = project(&t, other.id, "Fremd");
    let inv = t
        .core
        .invoices()
        .create_draft(c.id, d(2026, 12, 1))
        .unwrap();
    let mut input = draft_input(&inv, one_line());
    input.project_id = Some(p);
    let err = t.core.invoices().update_draft(inv.id, input).unwrap_err();
    assert_eq!(
        messages(err),
        [(
            "projectId".to_string(),
            "Projekt gehört zu einem anderen Kunden".to_string()
        )]
    );
    let issued = draft_with(&t, c.id, None, one_line());
    let err = t
        .core
        .invoices()
        .set_project(issued.id, Some(p))
        .unwrap_err();
    assert_eq!(messages(err)[0].1, "Projekt gehört zu einem anderen Kunden");
}

#[test]
fn closed_project_not_assignable_to_draft_but_kept() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap();
    let p = project(&t, c.id, "Alt");
    let inv = draft_with(&t, c.id, Some(p), one_line());
    let mut closed = t.core.projects().get(p).unwrap();
    closed.status = ProjectStatus::Closed;
    t.core
        .projects()
        .update(
            p,
            ProjectInput {
                customer_id: c.id,
                name: closed.name.clone(),
                status: ProjectStatus::Closed,
                ..Default::default()
            },
        )
        .unwrap();
    // Bestehende Zuordnung bleibt beim Autosave gültig.
    let again = t
        .core
        .invoices()
        .update_draft(inv.id, draft_input(&inv, one_line()))
        .unwrap();
    assert_eq!(again.project_id, Some(p));
    // Neu zuordnen geht nicht.
    let fresh = t
        .core
        .invoices()
        .create_draft(c.id, d(2026, 12, 1))
        .unwrap();
    let mut input = draft_input(&fresh, one_line());
    input.project_id = Some(p);
    let err = t.core.invoices().update_draft(fresh.id, input).unwrap_err();
    assert_eq!(
        messages(err)[0],
        ("projectId".into(), "Projekt ist abgeschlossen".into())
    );
}

#[test]
fn issued_invoice_assigned_later_keeps_pdf_and_snapshot() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap();
    let p = project(&t, c.id, "Später");
    let inv = draft_with(&t, c.id, None, one_line());
    let issued = t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    let snap_before = serde_json::to_string(&issued.snapshot).unwrap();
    let pdf = t.dir.path().join(issued.pdf_file.clone().unwrap());
    let bytes_before = std::fs::read(&pdf).unwrap();

    let after = t.core.invoices().set_project(issued.id, Some(p)).unwrap();
    assert_eq!(after.project_id, Some(p));
    assert_eq!(serde_json::to_string(&after.snapshot).unwrap(), snap_before);
    assert_eq!(after.pdf_sha256, issued.pdf_sha256);
    assert_eq!(std::fs::read(&pdf).unwrap(), bytes_before);

    let cleared = t.core.invoices().set_project(issued.id, None).unwrap();
    assert_eq!(cleared.project_id, None);
}

#[test]
fn storno_follows_assignment() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap();
    let p = project(&t, c.id, "Storno");
    let inv = draft_with(&t, c.id, Some(p), one_line());
    t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    let storno = t.core.invoices().cancel(inv.id, d(2026, 12, 2)).unwrap();
    assert_eq!(storno.project_id, Some(p), "storno inherits project");

    let q = project(&t, c.id, "Anderes");
    t.core.invoices().set_project(inv.id, Some(q)).unwrap();
    assert_eq!(
        t.core.invoices().get(storno.id).unwrap().project_id,
        Some(q)
    );
    t.core.invoices().set_project(storno.id, None).unwrap();
    assert_eq!(t.core.invoices().get(inv.id).unwrap().project_id, None);
}

#[test]
fn duplicate_keeps_active_project() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap();
    let p = project(&t, c.id, "Monatlich");
    let inv = draft_with(&t, c.id, Some(p), one_line());
    let dup = t.core.invoices().duplicate(inv.id, d(2026, 12, 2)).unwrap();
    assert_eq!(dup.project_id, Some(p));
    t.core
        .projects()
        .update(
            p,
            ProjectInput {
                customer_id: c.id,
                name: "Monatlich".into(),
                status: ProjectStatus::Closed,
                ..Default::default()
            },
        )
        .unwrap();
    let dup2 = t.core.invoices().duplicate(inv.id, d(2026, 12, 2)).unwrap();
    assert_eq!(dup2.project_id, None);
}

#[test]
fn project_customer_change_blocked_with_invoices() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap();
    let other = t.core.customers().create(customer_input("Andere")).unwrap();
    let p = project(&t, c.id, "Fest");
    draft_with(&t, c.id, Some(p), one_line());
    let err = t
        .core
        .projects()
        .update(
            p,
            ProjectInput {
                customer_id: other.id,
                name: "Fest".into(),
                ..Default::default()
            },
        )
        .unwrap_err();
    assert_eq!(
        messages(err),
        [(
            "customerId".to_string(),
            "Projekt hat Rechnungen – Kunde kann nicht mehr geändert werden".to_string()
        )]
    );
}

#[test]
fn project_delete_blocked_with_invoices() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap();
    let p = project(&t, c.id, "Fest");
    draft_with(&t, c.id, Some(p), one_line());
    let err = t.core.projects().delete(p).unwrap_err();
    assert_eq!(
        messages(err)[0].1,
        "Projekt hat Rechnungen – stattdessen abschließen"
    );
}

#[test]
fn summary_has_project_name() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap();
    let p = project(&t, c.id, "Relaunch");
    let inv = draft_with(&t, c.id, Some(p), one_line());
    let s = t
        .core
        .invoices()
        .list(None)
        .unwrap()
        .into_iter()
        .find(|s| s.id == inv.id)
        .unwrap();
    assert_eq!(s.project_id, Some(p));
    assert_eq!(s.project_name.as_deref(), Some("Relaunch"));
}

fn numbered_project(t: &TestCore, customer_id: Uuid) -> Uuid {
    t.core
        .projects()
        .create(ProjectInput {
            customer_id,
            name: "Website-Relaunch".into(),
            number: "P-7".into(),
            ..Default::default()
        })
        .unwrap()
        .id
}

fn rename(t: &TestCore, id: Uuid, name: &str) {
    let p = t.core.projects().get(id).unwrap();
    t.core
        .projects()
        .update(
            id,
            ProjectInput {
                customer_id: p.customer_id,
                name: name.into(),
                number: p.number,
                ..Default::default()
            },
        )
        .unwrap();
}

#[test]
fn snapshot_has_project_when_issued() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap();
    let p = numbered_project(&t, c.id);
    let inv = draft_with(&t, c.id, Some(p), one_line());
    let issued = t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    let sp = issued.snapshot.unwrap().project.unwrap();
    assert_eq!(sp.name, "Website-Relaunch");
    assert_eq!(sp.number, "P-7");
}

#[test]
fn late_assignment_not_in_snapshot() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap();
    let p = numbered_project(&t, c.id);
    let inv = draft_with(&t, c.id, None, one_line());
    t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    let after = t.core.invoices().set_project(inv.id, Some(p)).unwrap();
    assert!(after.snapshot.unwrap().project.is_none());
}

#[test]
fn storno_snapshot_keeps_original_project() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap();
    let p = numbered_project(&t, c.id);
    let inv = draft_with(&t, c.id, Some(p), one_line());
    t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    rename(&t, p, "Neuer Name");
    let storno = t.core.invoices().cancel(inv.id, d(2026, 12, 2)).unwrap();
    assert_eq!(
        storno.snapshot.unwrap().project.unwrap().name,
        "Website-Relaunch"
    );
}

#[test]
fn pdf_info_shows_project() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap();
    let p = numbered_project(&t, c.id);
    let inv = draft_with(&t, c.id, Some(p), one_line());
    let pdf = t.core.invoices().preview_pdf(inv.id).unwrap();
    let text = pdf_extract::extract_text_from_mem(&pdf).unwrap();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(text.contains("Projekt P-7 Website-Relaunch"), "{text}");
}

#[test]
fn cii_contains_procuring_project() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap();
    let p = numbered_project(&t, c.id);
    let inv = draft_with(&t, c.id, Some(p), one_line());
    let snap = t
        .core
        .invoices()
        .issue(inv.id, d(2026, 12, 1))
        .unwrap()
        .snapshot
        .unwrap();
    let xml = billings_core::einvoice::cii_xml(&snap, billings_core::einvoice::Profile::En16931);
    assert!(xml.contains(
        "<ram:SpecifiedProcuringProject><ram:ID>P-7</ram:ID><ram:Name>Website-Relaunch</ram:Name></ram:SpecifiedProcuringProject></ram:ApplicableHeaderTradeAgreement>"
    ));

    // Ohne Projektnummer (Nummernkreis aus) wird der Name zur Projektreferenz.
    let mut s = t.core.settings().get().unwrap();
    s.project_number_format = String::new();
    t.core.settings().save(s).unwrap();
    let q = t
        .core
        .projects()
        .create(ProjectInput {
            customer_id: c.id,
            name: "Ohne <Nummer>".into(),
            ..Default::default()
        })
        .unwrap()
        .id;
    let inv = draft_with(&t, c.id, Some(q), one_line());
    let snap = t
        .core
        .invoices()
        .issue(inv.id, d(2026, 12, 1))
        .unwrap()
        .snapshot
        .unwrap();
    let xml = billings_core::einvoice::cii_xml(&snap, billings_core::einvoice::Profile::En16931);
    assert!(
        xml.contains(
            "<ram:ID>Ohne &lt;Nummer&gt;</ram:ID><ram:Name>Ohne &lt;Nummer&gt;</ram:Name>"
        )
    );

    let plain = draft_with(&t, c.id, None, one_line());
    let snap = t
        .core
        .invoices()
        .issue(plain.id, d(2026, 12, 1))
        .unwrap()
        .snapshot
        .unwrap();
    let xml = billings_core::einvoice::cii_xml(&snap, billings_core::einvoice::Profile::En16931);
    assert!(!xml.contains("SpecifiedProcuringProject"));
}

#[test]
fn old_snapshot_without_project_still_loads() {
    let t = issuable_core();
    let c = t
        .core
        .customers()
        .create(customer_input("ACME GmbH"))
        .unwrap();
    let inv = draft_with(&t, c.id, None, one_line());
    let issued = t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    let mut json: serde_json::Value = serde_json::to_value(issued.snapshot.unwrap()).unwrap();
    json.as_object_mut().unwrap().remove("project");
    let snap: billings_core::model::invoice::InvoiceSnapshot =
        serde_json::from_value(json).unwrap();
    assert!(snap.project.is_none());
}
