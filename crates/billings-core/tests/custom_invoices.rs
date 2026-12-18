mod common;

use billings_core::error::CoreError;
use billings_core::model::custom::{
    CustomField, CustomModel, CustomValue, CustomValues, FieldInput, FieldPatch, FieldType,
};
use billings_core::model::customer::{CustomerInput, EInvoiceFormat};
use billings_core::model::invoice::{Invoice, InvoiceSnapshot};
use billings_core::model::offer::InstallmentInput;
use billings_core::model::project::ProjectInput;
use billings_core::model::time::{BillGrouping, BillHoursInput, TimeEntryInput};
use common::offer_setup::{accepted_offer, item};
use common::*;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn field(
    t: &TestCore,
    model: CustomModel,
    label: &str,
    field_type: FieldType,
    show_on_documents: bool,
) -> CustomField {
    field_full(t, model, label, field_type, show_on_documents, false, None)
}

fn field_full(
    t: &TestCore,
    model: CustomModel,
    label: &str,
    field_type: FieldType,
    show_on_documents: bool,
    required: bool,
    link_model: Option<CustomModel>,
) -> CustomField {
    t.core
        .custom_fields()
        .create_field(
            model,
            FieldInput {
                label: label.into(),
                key: None,
                field_type,
                required,
                options: Vec::new(),
                link_model,
                show_on_documents,
                applies_to: None,
            },
        )
        .unwrap()
}

fn vals(items: Vec<(&CustomField, CustomValue)>) -> CustomValues {
    items
        .into_iter()
        .map(|(f, v)| (f.id.to_string(), v))
        .collect()
}

fn text(s: &str) -> CustomValue {
    CustomValue::Text(s.into())
}

fn customer(t: &TestCore, name: &str, custom: Option<CustomValues>) -> Uuid {
    t.core
        .customers()
        .create(CustomerInput {
            custom,
            ..customer_input(name)
        })
        .unwrap()
        .id
}

/// Entwurf mit einer Position, Einleitungstext und eigenen Werten.
fn draft(t: &TestCore, customer: Uuid, intro: &str, custom: Option<CustomValues>) -> Invoice {
    let inv = t
        .core
        .invoices()
        .create_draft(customer, d(2026, 12, 1))
        .unwrap();
    let mut input = draft_input(&inv, vec![line("Beratung", dec!(2), dec!(100), dec!(19))]);
    input.intro_text = intro.into();
    input.custom = custom;
    t.core.invoices().update_draft(inv.id, input).unwrap()
}

fn issue(t: &TestCore, id: Uuid) -> Invoice {
    t.core.invoices().issue(id, d(2026, 12, 1)).unwrap()
}

fn issue_fields(e: CoreError) -> Vec<(String, String)> {
    match e {
        CoreError::Validation(v) => v.into_iter().map(|i| (i.field, i.message)).collect(),
        other => panic!("expected validation, got {other:?}"),
    }
}

/// Kontaktfeld „Branche“ = IT, Rechnungsfeld „Kostenstelle“ = 4711, beide auf Dokumenten.
struct Standard {
    t: TestCore,
    customer: Uuid,
    branche: CustomField,
    kostenstelle: CustomField,
    draft: Invoice,
}

fn standard() -> Standard {
    let t = issuable_core();
    let branche = field(&t, CustomModel::Customer, "Branche", FieldType::Text, true);
    let kostenstelle = field(
        &t,
        CustomModel::Invoice,
        "Kostenstelle",
        FieldType::Text,
        true,
    );
    let customer = customer(&t, "ACME GmbH", Some(vals(vec![(&branche, text("IT"))])));
    let draft = draft(
        &t,
        customer,
        "KSt {rechnung.kostenstelle}",
        Some(vals(vec![(&kostenstelle, text("4711"))])),
    );
    Standard {
        t,
        customer,
        branche,
        kostenstelle,
        draft,
    }
}

fn snapshot(inv: &Invoice) -> InvoiceSnapshot {
    inv.snapshot.clone().expect("snapshot")
}

#[test]
fn draft_saves_invoice_custom_values() {
    let s = standard();
    let values =
        s.t.core
            .custom_fields()
            .values(CustomModel::Invoice, s.draft.id)
            .unwrap();
    assert_eq!(values, vals(vec![(&s.kostenstelle, text("4711"))]));

    // `custom: None` lässt die Werte unverändert.
    let mut input = draft_input(
        &s.draft,
        vec![line("Beratung", dec!(2), dec!(100), dec!(19))],
    );
    input.custom = None;
    s.t.core.invoices().update_draft(s.draft.id, input).unwrap();
    let values =
        s.t.core
            .custom_fields()
            .values(CustomModel::Invoice, s.draft.id)
            .unwrap();
    assert_eq!(values, vals(vec![(&s.kostenstelle, text("4711"))]));
}

#[test]
fn required_invoice_field_blocks_issue_not_save() {
    let t = issuable_core();
    let po = field_full(
        &t,
        CustomModel::Invoice,
        "Bestellfreigabe",
        FieldType::Text,
        false,
        true,
        None,
    );
    let c = customer(&t, "ACME GmbH", None);
    // Speichern ohne Wert klappt, auch mit ausdrücklich leeren Werten.
    let inv = draft(&t, c, "", None);
    let inv = {
        let mut input = draft_input(&inv, vec![line("Beratung", dec!(2), dec!(100), dec!(19))]);
        input.custom = Some(CustomValues::new());
        t.core.invoices().update_draft(inv.id, input).unwrap()
    };
    let check = t
        .core
        .invoices()
        .issue_check(inv.id, d(2026, 12, 1))
        .unwrap();
    let field = format!("custom.{}", po.id);
    let found = check
        .issues
        .iter()
        .find(|i| i.field == field)
        .expect("issue for required field");
    assert_eq!(found.message, "Pflichtfeld „Bestellfreigabe“ fehlt");
    let err = t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap_err();
    assert!(issue_fields(err).iter().any(|(f, _)| *f == field));

    // Mit Wert lässt sich die Rechnung stellen.
    let mut input = draft_input(&inv, vec![line("Beratung", dec!(2), dec!(100), dec!(19))]);
    input.custom = Some(vals(vec![(&po, text("PO-1"))]));
    t.core.invoices().update_draft(inv.id, input).unwrap();
    issue(&t, inv.id);
}

#[test]
fn unknown_placeholder_blocks_issue() {
    let t = issuable_core();
    let c = customer(&t, "ACME GmbH", None);
    let inv = draft(&t, c, "Kostenstelle: {rechnung.gibtsnicht}", None);
    let check = t
        .core
        .invoices()
        .issue_check(inv.id, d(2026, 12, 1))
        .unwrap();
    let found = check
        .issues
        .iter()
        .find(|i| i.field == "introText")
        .expect("issue on introText");
    assert_eq!(found.message, "Unbekanntes Feld: {rechnung.gibtsnicht}");
    let err = t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap_err();
    assert!(issue_fields(err).iter().any(|(f, _)| f == "introText"));
    // Die Vorschau zeigt den Entwurf trotzdem.
    assert!(!t.core.invoices().preview_svg(inv.id).unwrap().is_empty());
    assert!(!t.core.invoices().preview_pdf(inv.id).unwrap().is_empty());
}

#[test]
fn issue_freezes_values_and_resolved_texts() {
    let s = standard();
    let snap = snapshot(&issue(&s.t, s.draft.id));
    assert_eq!(snap.intro_text, "KSt 4711");
    let pairs: Vec<(CustomModel, &str, &str, &str)> = snap
        .custom_fields
        .iter()
        .map(|f| (f.model, f.key.as_str(), f.label.as_str(), f.value.as_str()))
        .collect();
    assert_eq!(
        pairs,
        vec![
            (CustomModel::Customer, "branche", "Branche", "IT"),
            (CustomModel::Invoice, "kostenstelle", "Kostenstelle", "4711"),
        ]
    );
    assert!(snap.custom_fields.iter().all(|f| f.show_on_documents));
    assert_eq!(snap.custom_fields[0].field_type, FieldType::Text);
}

#[test]
fn issued_invoice_unchanged_after_rename_archive_delete() {
    let s = standard();
    let issued = issue(&s.t, s.draft.id);
    let before_svg = s.t.core.invoices().preview_svg(issued.id).unwrap();
    let before_snap = snapshot(&issued);
    let cf = s.t.core.custom_fields();

    cf.update_field(
        s.kostenstelle.id,
        FieldPatch {
            label: "KSt neu".into(),
            key: "kst".into(),
            required: false,
            options: Vec::new(),
            show_on_documents: true,
            applies_to: None,
        },
    )
    .unwrap();
    s.t.core
        .customers()
        .update(
            s.customer,
            CustomerInput {
                custom: Some(vals(vec![(&s.branche, text("Handel"))])),
                ..customer_input("ACME Neu GmbH")
            },
        )
        .unwrap();
    assert_eq!(
        s.t.core.invoices().preview_svg(issued.id).unwrap(),
        before_svg
    );
    cf.archive_field(s.kostenstelle.id).unwrap();
    cf.archive_field(s.branche.id).unwrap();
    assert_eq!(
        s.t.core.invoices().preview_svg(issued.id).unwrap(),
        before_svg
    );
    cf.delete_field(s.kostenstelle.id).unwrap();
    cf.delete_field(s.branche.id).unwrap();
    assert_eq!(
        s.t.core.invoices().preview_svg(issued.id).unwrap(),
        before_svg
    );
    let after = s.t.core.invoices().get(issued.id).unwrap();
    assert_eq!(snapshot(&after), before_snap);
}

#[test]
fn info_block_shows_document_fields_in_order() {
    let t = issuable_core();
    // Rechnungsfeld zuerst angelegt: die Reihenfolge folgt trotzdem Kontakt, Projekt, Rechnung.
    let kst = field(
        &t,
        CustomModel::Invoice,
        "Kostenstelle",
        FieldType::Text,
        true,
    );
    let leer = field(&t, CustomModel::Invoice, "Leer", FieldType::Text, true);
    let intern = field(&t, CustomModel::Invoice, "Intern", FieldType::Text, false);
    let phase = field(&t, CustomModel::Project, "Phase", FieldType::Text, true);
    let branche = field(&t, CustomModel::Customer, "Branche", FieldType::Text, true);
    let groesse = field(&t, CustomModel::Customer, "Größe", FieldType::Number, true);
    let c = customer(
        &t,
        "ACME GmbH",
        Some(vals(vec![
            (&branche, text("IT")),
            (&groesse, CustomValue::Number(dec!(1234.5))),
        ])),
    );
    let p = t
        .core
        .projects()
        .create(ProjectInput {
            customer_id: c,
            name: "Relaunch".into(),
            custom: Some(vals(vec![(&phase, text("Umsetzung"))])),
            ..Default::default()
        })
        .unwrap()
        .id;
    let inv = draft(
        &t,
        c,
        "",
        Some(vals(vec![(&kst, text("4711")), (&intern, text("geheim"))])),
    );
    let mut input = draft_input(&inv, vec![line("Beratung", dec!(2), dec!(100), dec!(19))]);
    input.project_id = Some(p);
    t.core.invoices().update_draft(inv.id, input).unwrap();
    let snap = snapshot(&issue(&t, inv.id));

    let info = billings_core::pdf::info_rows(&snap, false);
    let custom: Vec<[String; 2]> = info
        .iter()
        .filter(|[l, _]| {
            [
                "Branche",
                "Größe",
                "Phase",
                "Kostenstelle",
                "Leer",
                "Intern",
            ]
            .contains(&l.as_str())
        })
        .cloned()
        .collect();
    let row = |a: &str, b: &str| [a.to_string(), b.to_string()];
    assert_eq!(
        custom,
        vec![
            row("Branche", "IT"),
            row("Größe", "1.234,5"),
            row("Phase", "Umsetzung"),
            row("Kostenstelle", "4711"),
        ]
    );
    // Eigene Felder stehen hinter den bestehenden Zeilen.
    assert_eq!(info.last().unwrap(), &row("Kostenstelle", "4711"));
    assert!(!info.iter().any(|[_, v]| v == "geheim"));
    let _ = leer;
}

#[test]
fn deleted_link_target_prints_placeholder_text() {
    let t = issuable_core();
    let mutter = field_full(
        &t,
        CustomModel::Customer,
        "Mutterfirma",
        FieldType::Link,
        true,
        false,
        Some(CustomModel::Customer),
    );
    let parent = customer(&t, "Holding AG", None);
    let c = customer(
        &t,
        "ACME GmbH",
        Some(vals(vec![(&mutter, CustomValue::Link(parent))])),
    );
    t.core.customers().delete(parent).unwrap();
    let inv = draft(&t, c, "Konzern: {kunde.mutterfirma}", None);
    let snap = snapshot(&issue(&t, inv.id));
    let info = billings_core::pdf::info_rows(&snap, false);
    assert!(info.contains(&["Mutterfirma".to_string(), "(gelöscht)".to_string()]));
    assert_eq!(snap.intro_text, "Konzern: (gelöscht)");
}

#[test]
fn einvoice_note_contains_resolved_text() {
    let s = standard();
    let mut settings = s.t.core.settings().get().unwrap();
    settings.company.email = "rechnung@example.com".into();
    settings.company.phone = "+49 221 123456".into();
    s.t.core.settings().save(settings).unwrap();
    s.t.core
        .customers()
        .update(
            s.customer,
            CustomerInput {
                email: "einkauf@acme.example".into(),
                leitweg_id: "04011000-12345-34".into(),
                e_invoice_format: EInvoiceFormat::Xrechnung,
                custom: None,
                ..customer_input("ACME GmbH")
            },
        )
        .unwrap();
    let mut input = draft_input(
        &s.draft,
        vec![line("Beratung", dec!(2), dec!(100), dec!(19))],
    );
    input.buyer_reference = "04011000-12345-34".into();
    s.t.core.invoices().update_draft(s.draft.id, input).unwrap();
    let issued = issue(&s.t, s.draft.id);
    let xml = std::fs::read_to_string(
        s.t.core
            .data_dir()
            .join(issued.xml_file.as_ref().expect("xml file")),
    )
    .unwrap();
    assert!(xml.contains("KSt 4711"), "{xml}");
    assert!(!xml.contains("{rechnung.kostenstelle}"));
}

#[test]
fn cancellation_copies_frozen_fields() {
    let s = standard();
    let issued = issue(&s.t, s.draft.id);
    let original = snapshot(&issued);
    let cf = s.t.core.custom_fields();
    cf.update_field(
        s.branche.id,
        FieldPatch {
            label: "Sektor".into(),
            key: "sektor".into(),
            required: false,
            options: Vec::new(),
            show_on_documents: true,
            applies_to: None,
        },
    )
    .unwrap();
    s.t.core
        .customers()
        .update(
            s.customer,
            CustomerInput {
                custom: Some(vals(vec![(&s.branche, text("Handel"))])),
                ..customer_input("ACME GmbH")
            },
        )
        .unwrap();
    let storno =
        s.t.core
            .invoices()
            .cancel(issued.id, d(2026, 12, 2))
            .unwrap();
    assert_eq!(snapshot(&storno).custom_fields, original.custom_fields);
    assert!(
        s.t.core
            .custom_fields()
            .values(CustomModel::Invoice, storno.id)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn duplicate_copies_current_values() {
    let s = standard();
    let issued = issue(&s.t, s.draft.id);
    let copy =
        s.t.core
            .invoices()
            .duplicate(issued.id, d(2026, 12, 5))
            .unwrap();
    let cf = s.t.core.custom_fields();
    assert_eq!(
        cf.values(CustomModel::Invoice, copy.id).unwrap(),
        cf.values(CustomModel::Invoice, issued.id).unwrap()
    );
    assert_eq!(
        cf.values(CustomModel::Invoice, copy.id).unwrap(),
        vals(vec![(&s.kostenstelle, text("4711"))])
    );
    // Der kopierte Entwurf bleibt bearbeitbar und löschbar.
    s.t.core.invoices().delete_draft(copy.id).unwrap();
}

#[test]
fn derived_drafts_start_empty() {
    let t = issuable_core();
    let kst = field(
        &t,
        CustomModel::Invoice,
        "Kostenstelle",
        FieldType::Text,
        true,
    );
    let cf = t.core.custom_fields();

    let o = accepted_offer(
        &t,
        vec![item("Konzept", dec!(10), dec!(100), dec!(19))],
        Vec::new(),
    );
    // Eine Rechnung mit Wert gibt es schon; abgeleitete Entwürfe übernehmen ihn nicht.
    let other = draft(
        &t,
        o.customer_id,
        "",
        Some(vals(vec![(&kst, text("4711"))])),
    );
    assert!(
        !cf.values(CustomModel::Invoice, other.id)
            .unwrap()
            .is_empty()
    );

    let from_offer = t
        .core
        .offers()
        .create_invoice(o.id, d(2026, 12, 4))
        .unwrap();
    assert!(
        cf.values(CustomModel::Invoice, from_offer.id)
            .unwrap()
            .is_empty()
    );
    t.core.invoices().delete_draft(from_offer.id).unwrap();

    let installment = t
        .core
        .offers()
        .create_installment(
            o.id,
            InstallmentInput {
                label: "Abschlag".into(),
                percent: Some(dec!(30)),
                net: None,
                service_time: billings_core::model::invoice::ServiceTime::Period {
                    from: d(2026, 12, 1),
                    to: d(2026, 12, 31),
                },
            },
            d(2026, 12, 4),
        )
        .unwrap();
    assert!(
        cf.values(CustomModel::Invoice, installment.id)
            .unwrap()
            .is_empty()
    );

    let project = o.project_id.expect("offer has a project");
    let entry = t
        .core
        .time()
        .create(TimeEntryInput {
            project_id: project,
            date: d(2026, 11, 3),
            minutes: 60,
            note: "Workshop".into(),
            article_id: None,
            billable: true,
            quantity: None,
        })
        .unwrap()
        .id;
    let billed = t
        .core
        .time()
        .bill(
            BillHoursInput {
                project_id: project,
                entry_ids: vec![entry],
                grouping: BillGrouping::Single,
                draft_id: None,
                title: Some("Stunden".into()),
                unit_price: Some(dec!(100)),
                tax_rate: Some(dec!(19)),
                time_report: false,
                overrides: Vec::new(),
            },
            d(2026, 12, 4),
        )
        .unwrap();
    assert!(
        cf.values(CustomModel::Invoice, billed.id)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn old_snapshot_without_custom_fields_reads() {
    let s = standard();
    let issued = issue(&s.t, s.draft.id);
    let conn = rusqlite::Connection::open(s.t.core.db_path()).unwrap();
    let json: String = conn
        .query_row(
            "SELECT snapshot FROM invoices WHERE id = ?1",
            [issued.id.to_string()],
            |r| r.get(0),
        )
        .unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(
        value
            .as_object_mut()
            .unwrap()
            .remove("customFields")
            .is_some()
    );
    conn.execute(
        "UPDATE invoices SET snapshot = ?2 WHERE id = ?1",
        rusqlite::params![issued.id.to_string(), value.to_string()],
    )
    .unwrap();
    drop(conn);
    let reread = s.t.core.invoices().get(issued.id).unwrap();
    assert!(snapshot(&reread).custom_fields.is_empty());
    assert!(
        !s.t.core
            .invoices()
            .preview_svg(issued.id)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn issued_values_are_read_only() {
    let s = standard();
    let issued = issue(&s.t, s.draft.id);
    let mut input = draft_input(
        &issued,
        vec![line("Beratung", dec!(2), dec!(100), dec!(19))],
    );
    input.custom = Some(vals(vec![(&s.kostenstelle, text("9999"))]));
    let err =
        s.t.core
            .invoices()
            .update_draft(issued.id, input)
            .unwrap_err();
    assert!(matches!(err, CoreError::NotDraft), "{err:?}");
    assert_eq!(
        s.t.core
            .custom_fields()
            .values(CustomModel::Invoice, issued.id)
            .unwrap(),
        vals(vec![(&s.kostenstelle, text("4711"))])
    );
}
