mod common;

use billings_core::error::CoreError;
use billings_core::model::custom::{
    CustomField, CustomModel, CustomValue, CustomValues, FieldInput, FieldPatch, FieldType,
};
use billings_core::model::invoice::InvoiceSnapshot;
use billings_core::model::offer::{Offer, OfferInput, OfferSnapshot, OrderConfirmationInput};
use billings_core::model::project::ProjectInput;
use common::offer_setup::{item, messages, offer_input};
use common::*;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn field(t: &TestCore, model: CustomModel, label: &str, required: bool) -> CustomField {
    t.core
        .custom_fields()
        .create_field(
            model,
            FieldInput {
                label: label.into(),
                key: None,
                field_type: FieldType::Text,
                required,
                options: Vec::new(),
                link_model: None,
                show_on_documents: true,
                applies_to: None,
            },
        )
        .unwrap()
}

fn vals(items: Vec<(&CustomField, &str)>) -> CustomValues {
    items
        .into_iter()
        .map(|(f, v)| (f.id.to_string(), CustomValue::Text(v.into())))
        .collect()
}

struct Setup {
    t: TestCore,
    customer: Uuid,
    project: Uuid,
    branche: CustomField,
    phase: CustomField,
    woche: CustomField,
}

fn setup() -> Setup {
    let t = issuable_core();
    let branche = field(&t, CustomModel::Customer, "Branche", false);
    let phase = field(&t, CustomModel::Project, "Phase", false);
    let woche = field(&t, CustomModel::Offer, "Lieferwoche", false);
    let customer = t
        .core
        .customers()
        .create(billings_core::model::customer::CustomerInput {
            custom: Some(vals(vec![(&branche, "IT")])),
            ..customer_input("ACME GmbH")
        })
        .unwrap()
        .id;
    let project = t
        .core
        .projects()
        .create(ProjectInput {
            customer_id: customer,
            name: "Relaunch".into(),
            custom: Some(vals(vec![(&phase, "Umsetzung")])),
            ..Default::default()
        })
        .unwrap()
        .id;
    Setup {
        t,
        customer,
        project,
        branche,
        phase,
        woche,
    }
}

fn input(s: &Setup, o: &Offer, intro: &str, custom: Option<CustomValues>) -> OfferInput {
    let mut i = offer_input(
        o,
        vec![item("Basis", dec!(1), dec!(1000), dec!(19))],
        Vec::new(),
    );
    i.project_id = Some(s.project);
    i.intro_text = intro.into();
    i.custom = custom;
    i
}

/// Entwurf mit Lieferwoche „KW 12“ und einem Einleitungstext.
fn draft(s: &Setup, intro: &str) -> Offer {
    let o =
        s.t.core
            .offers()
            .create_draft(s.customer, d(2026, 12, 2))
            .unwrap();
    let custom = Some(vals(vec![(&s.woche, "KW 12")]));
    s.t.core
        .offers()
        .update_draft(o.id, input(s, &o, intro, custom))
        .unwrap()
}

fn svg(t: &TestCore, id: Uuid) -> String {
    t.core.offers().preview_svg(id).unwrap().join("\n")
}

fn pdf_text(t: &TestCore, id: Uuid) -> String {
    let pdf = t.core.offers().preview_pdf(id).unwrap();
    let text = pdf_extract::extract_text_from_mem(&pdf).unwrap();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn offer_draft_saves_values() {
    let s = setup();
    let o = draft(&s, "");
    let cf = s.t.core.custom_fields();
    let expected = vals(vec![(&s.woche, "KW 12")]);
    assert_eq!(cf.values(CustomModel::Offer, o.id).unwrap(), expected);
    // `custom: None` lässt die Werte unverändert.
    s.t.core
        .offers()
        .update_draft(o.id, input(&s, &o, "", None))
        .unwrap();
    assert_eq!(cf.values(CustomModel::Offer, o.id).unwrap(), expected);
    // Die Vorschau zeigt Kontakt-, Projekt- und Angebotsfelder.
    let text = pdf_text(&s.t, o.id);
    for needle in ["Branche", "Phase", "Lieferwoche", "KW 12", "Umsetzung"] {
        assert!(
            text.contains(needle),
            "{needle} fehlt in der Vorschau: {text}"
        );
    }
}

#[test]
fn required_offer_field_blocks_finalize() {
    let s = setup();
    let pflicht = field(&s.t, CustomModel::Offer, "Freigabe", true);
    let o = draft(&s, "");
    // Speichern bleibt möglich, Abschließen nicht.
    let err =
        s.t.core
            .offers()
            .finalize(o.id, d(2026, 12, 2))
            .unwrap_err();
    assert_eq!(
        messages(err),
        vec![(
            format!("custom.{}", pflicht.id),
            "Pflichtfeld „Freigabe“ fehlt".to_string()
        )]
    );
    let mut values = vals(vec![(&s.woche, "KW 12")]);
    values.extend(vals(vec![(&pflicht, "ok")]));
    s.t.core
        .offers()
        .update_draft(o.id, input(&s, &o, "", Some(values)))
        .unwrap();
    s.t.core.offers().finalize(o.id, d(2026, 12, 2)).unwrap();
}

#[test]
fn unknown_placeholder_blocks_finalize() {
    let s = setup();
    let o = draft(&s, "Gruß {kunde.gibtesnicht}");
    let err =
        s.t.core
            .offers()
            .finalize(o.id, d(2026, 12, 2))
            .unwrap_err();
    assert_eq!(
        messages(err),
        vec![(
            "introText".to_string(),
            "Unbekanntes Feld: {kunde.gibtesnicht}".to_string()
        )]
    );
}

#[test]
fn open_offer_values_editable_until_accepted() {
    let s = setup();
    let o = draft(&s, "");
    let o = s.t.core.offers().finalize(o.id, d(2026, 12, 2)).unwrap();
    let cf = s.t.core.custom_fields();
    let values = vals(vec![(&s.woche, "KW 13")]);
    s.t.core
        .offers()
        .update_draft(o.id, input(&s, &o, "", Some(values.clone())))
        .unwrap();
    assert_eq!(cf.values(CustomModel::Offer, o.id).unwrap(), values);
    // Der im offenen Zustand gesetzte Wert landet im Snapshot der Annahme.
    let o =
        s.t.core
            .offers()
            .accept(o.id, vec![], d(2026, 12, 3))
            .unwrap();
    let frozen_woche = frozen(&s.t, o.id)
        .custom_fields
        .into_iter()
        .find(|f| f.key == "lieferwoche")
        .unwrap();
    assert_eq!(frozen_woche.value, "KW 13");
    // Angenommene Angebote sind eingefroren.
    let err =
        s.t.core
            .offers()
            .update_draft(
                o.id,
                input(&s, &o, "", Some(vals(vec![(&s.woche, "KW 14")]))),
            )
            .unwrap_err();
    assert!(
        matches!(err, CoreError::NotDraft | CoreError::Validation(_)),
        "{err:?}"
    );
    assert_eq!(cf.values(CustomModel::Offer, o.id).unwrap(), values);
}

fn frozen(t: &TestCore, id: Uuid) -> OfferSnapshot {
    let conn = rusqlite::Connection::open(t.core.db_path()).unwrap();
    let json: String = conn
        .query_row(
            "SELECT snapshot FROM offers WHERE id = ?1",
            [id.to_string()],
            |r| r.get(0),
        )
        .unwrap();
    serde_json::from_str(&json).unwrap()
}

#[test]
fn accept_freezes_custom_fields() {
    let s = setup();
    let o = draft(&s, "Lieferung {angebot.lieferwoche}");
    let o = s.t.core.offers().finalize(o.id, d(2026, 12, 2)).unwrap();
    let o =
        s.t.core
            .offers()
            .accept(o.id, vec![], d(2026, 12, 3))
            .unwrap();
    let snap = frozen(&s.t, o.id);
    let got: Vec<(&str, &str)> = snap
        .custom_fields
        .iter()
        .map(|f| (f.key.as_str(), f.value.as_str()))
        .collect();
    assert_eq!(
        got,
        vec![
            ("branche", "IT"),
            ("phase", "Umsetzung"),
            ("lieferwoche", "KW 12")
        ]
    );
    let before = svg(&s.t, o.id);
    let text = pdf_text(&s.t, o.id);
    assert!(text.contains("Lieferung KW 12"), "{text}");
    assert!(text.contains("Branche IT"), "{text}");

    // Spätere Änderungen an Kontakt, Projekt und Feldern ändern das PDF nicht.
    s.t.core
        .customers()
        .update(
            s.customer,
            billings_core::model::customer::CustomerInput {
                custom: Some(vals(vec![(&s.branche, "Handel")])),
                ..customer_input("ACME GmbH")
            },
        )
        .unwrap();
    let cf = s.t.core.custom_fields();
    cf.update_field(
        s.woche.id,
        FieldPatch {
            label: "Woche neu".into(),
            key: "woche".into(),
            required: false,
            options: Vec::new(),
            show_on_documents: true,
            applies_to: None,
        },
    )
    .unwrap();
    assert_eq!(svg(&s.t, o.id), before);
    cf.archive_field(s.woche.id).unwrap();
    cf.archive_field(s.phase.id).unwrap();
    assert_eq!(svg(&s.t, o.id), before);
    cf.delete_field(s.woche.id).unwrap();
    assert_eq!(svg(&s.t, o.id), before);
    assert_eq!(frozen(&s.t, o.id), snap);
}

#[test]
fn old_offer_snapshot_without_custom_fields_reads() {
    let s = setup();
    let o = draft(&s, "");
    let o = s.t.core.offers().finalize(o.id, d(2026, 12, 2)).unwrap();
    let o =
        s.t.core
            .offers()
            .accept(o.id, vec![], d(2026, 12, 3))
            .unwrap();
    let conn = rusqlite::Connection::open(s.t.core.db_path()).unwrap();
    let json: String = conn
        .query_row(
            "SELECT snapshot FROM offers WHERE id = ?1",
            [o.id.to_string()],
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
        "UPDATE offers SET snapshot = ?2 WHERE id = ?1",
        rusqlite::params![o.id.to_string(), value.to_string()],
    )
    .unwrap();
    drop(conn);
    assert!(frozen(&s.t, o.id).custom_fields.is_empty());
    assert!(!s.t.core.offers().preview_svg(o.id).unwrap().is_empty());
}

fn confirmation_snapshot(t: &TestCore, id: Uuid) -> InvoiceSnapshot {
    let conn = rusqlite::Connection::open(t.core.db_path()).unwrap();
    let json: String = conn
        .query_row(
            "SELECT snapshot FROM order_confirmations WHERE id = ?1",
            [id.to_string()],
            |r| r.get(0),
        )
        .unwrap();
    serde_json::from_str(&json).unwrap()
}

fn accepted(s: &Setup) -> Offer {
    let o = draft(s, "");
    let o = s.t.core.offers().finalize(o.id, d(2026, 12, 2)).unwrap();
    s.t.core
        .offers()
        .accept(o.id, vec![], d(2026, 12, 3))
        .unwrap()
}

#[test]
fn confirmation_resolves_offer_and_customer_placeholders() {
    let s = setup();
    let o = accepted(&s);
    let number = o.number.clone().unwrap();
    let ab =
        s.t.core
            .offers()
            .confirm(
                o.id,
                OrderConfirmationInput {
                    date: d(2026, 12, 4),
                    intro_text: "Zu {Nummer}: {angebot.lieferwoche}".into(),
                    closing_text: "Branche {kunde.branche}, Phase {projekt.phase}".into(),
                },
            )
            .unwrap();
    assert_eq!(ab.intro_text, format!("Zu {number}: KW 12"));
    assert_eq!(ab.closing_text, "Branche IT, Phase Umsetzung");
    let snap = confirmation_snapshot(&s.t, ab.id);
    assert_eq!(snap.intro_text, ab.intro_text);
    let rows = billings_core::pdf::info_rows(&snap, false);
    assert!(rows.contains(&["Lieferwoche".to_string(), "KW 12".to_string()]));
    assert!(rows.contains(&["Branche".to_string(), "IT".to_string()]));

    // Spätere Änderungen wirken nicht auf weitere Bestätigungen: der Stand ist eingefroren.
    s.t.core
        .customers()
        .update(
            s.customer,
            billings_core::model::customer::CustomerInput {
                custom: Some(vals(vec![(&s.branche, "Handel")])),
                ..customer_input("ACME GmbH")
            },
        )
        .unwrap();
    let second =
        s.t.core
            .offers()
            .confirm(
                o.id,
                OrderConfirmationInput {
                    date: d(2026, 12, 5),
                    intro_text: String::new(),
                    closing_text: "Branche {kunde.branche}".into(),
                },
            )
            .unwrap();
    assert_eq!(second.closing_text, "Branche IT");

    // Unbekannte Platzhalter verhindern die Bestätigung.
    let err =
        s.t.core
            .offers()
            .confirm(
                o.id,
                OrderConfirmationInput {
                    date: d(2026, 12, 6),
                    intro_text: "{angebot.gibtesnicht}".into(),
                    closing_text: String::new(),
                },
            )
            .unwrap_err();
    assert_eq!(
        messages(err),
        vec![(
            "introText".to_string(),
            "Unbekanntes Feld: {angebot.gibtesnicht}".to_string()
        )]
    );
    assert_eq!(s.t.core.offers().confirmations(o.id).unwrap().len(), 2);
}

#[test]
fn offer_placeholders_not_available_in_invoice_texts() {
    let s = setup();
    let inv =
        s.t.core
            .invoices()
            .create_draft(s.customer, d(2026, 12, 1))
            .unwrap();
    let mut i = draft_input(&inv, vec![line("Beratung", dec!(1), dec!(100), dec!(19))]);
    i.intro_text = "Woche {angebot.lieferwoche}".into();
    s.t.core.invoices().update_draft(inv.id, i).unwrap();
    let err =
        s.t.core
            .invoices()
            .issue(inv.id, d(2026, 12, 1))
            .unwrap_err();
    assert_eq!(
        messages(err),
        vec![(
            "introText".to_string(),
            "Unbekanntes Feld: {angebot.lieferwoche}".to_string()
        )]
    );
}

#[test]
fn offer_duplicate_copies_current_values() {
    let s = setup();
    let o = accepted(&s);
    let copy = s.t.core.offers().duplicate(o.id, d(2026, 12, 9)).unwrap();
    let cf = s.t.core.custom_fields();
    assert_eq!(
        cf.values(CustomModel::Offer, copy.id).unwrap(),
        vals(vec![(&s.woche, "KW 12")])
    );
    // Die Kopie ist ein bearbeitbarer, löschbarer Entwurf.
    let values = vals(vec![(&s.woche, "KW 14")]);
    s.t.core
        .offers()
        .update_draft(copy.id, input(&s, &copy, "", Some(values.clone())))
        .unwrap();
    assert_eq!(cf.values(CustomModel::Offer, copy.id).unwrap(), values);
    assert_eq!(
        cf.values(CustomModel::Offer, o.id).unwrap(),
        vals(vec![(&s.woche, "KW 12")])
    );
}

#[test]
fn offer_draft_with_custom_value_can_be_deleted() {
    let s = setup();
    let o = draft(&s, "");
    s.t.core.offers().delete_draft(o.id).unwrap();
    assert!(s.t.core.offers().get(o.id).is_err());
}

#[test]
fn project_with_custom_value_can_be_deleted() {
    let s = setup();
    let p =
        s.t.core
            .projects()
            .create(ProjectInput {
                customer_id: s.customer,
                name: "Wegwerf".into(),
                custom: Some(vals(vec![(&s.phase, "Planung")])),
                ..Default::default()
            })
            .unwrap();
    s.t.core.projects().delete(p.id).unwrap();
    assert!(s.t.core.projects().get(p.id).is_err());
}

fn patch_of(f: &CustomField) -> FieldPatch {
    FieldPatch {
        label: f.label.clone(),
        key: f.key.clone(),
        required: f.required,
        options: f.options.clone(),
        show_on_documents: f.show_on_documents,
        applies_to: None,
    }
}

/// Ein beim Annehmen leeres Feld: spätere Schlüsseländerung, Archivieren und Löschen ändern
/// das angenommene Angebot nicht (der Text wird beim Annehmen aufgelöst eingefroren).
#[test]
fn accepted_offer_text_survives_changes_to_empty_field() {
    let s = setup();
    let leer = field(&s.t, CustomModel::Offer, "Leer", false);
    let o = draft(&s, "Leer: {angebot.leer}\nBranche {kunde.branche}");
    let o = s.t.core.offers().finalize(o.id, d(2026, 12, 2)).unwrap();
    let o =
        s.t.core
            .offers()
            .accept(o.id, vec![], d(2026, 12, 3))
            .unwrap();
    let before = svg(&s.t, o.id);
    let text = pdf_text(&s.t, o.id);
    assert!(text.contains("Branche IT"), "{text}");
    assert!(!text.contains("{"), "{text}");

    let cf = s.t.core.custom_fields();
    let mut p = patch_of(&leer);
    p.key = "anders".into();
    cf.update_field(leer.id, p).unwrap();
    assert_eq!(svg(&s.t, o.id), before);
    cf.archive_field(leer.id).unwrap();
    assert_eq!(svg(&s.t, o.id), before);
    cf.delete_field(leer.id).unwrap();
    assert_eq!(svg(&s.t, o.id), before);
    let text = pdf_text(&s.t, o.id);
    assert!(text.contains("Branche IT"), "{text}");
}

/// Offene Angebote sind noch bearbeitbar: eine Schlüsseländerung schreibt ihre Texte um und
/// die Verwendung listet sie.
#[test]
fn open_offer_key_change_rewrites_text_and_counts_as_usage() {
    let s = setup();
    let o = draft(&s, "Branche {kunde.branche}");
    let o = s.t.core.offers().finalize(o.id, d(2026, 12, 2)).unwrap();
    let cf = s.t.core.custom_fields();
    let usage = cf.usage(s.branche.id).unwrap();
    assert_eq!(
        usage.drafts,
        vec![format!("Angebot {}", o.number.clone().unwrap())]
    );
    let mut p = patch_of(&s.branche);
    p.key = "sektor".into();
    cf.update_field(s.branche.id, p).unwrap();
    assert_eq!(
        s.t.core.offers().get(o.id).unwrap().intro_text,
        "Branche {kunde.sektor}"
    );
    let o =
        s.t.core
            .offers()
            .accept(o.id, vec![], d(2026, 12, 3))
            .unwrap();
    assert!(pdf_text(&s.t, o.id).contains("Branche IT"));
}

#[test]
fn accept_checks_placeholders_and_required_fields() {
    let s = setup();
    let o = draft(&s, "");
    let o = s.t.core.offers().finalize(o.id, d(2026, 12, 2)).unwrap();
    // Offene Angebote bleiben bearbeitbar; ein unbekannter Platzhalter verhindert die Annahme.
    s.t.core
        .offers()
        .update_draft(o.id, input(&s, &o, "Gruß {kunde.gibtesnicht}", None))
        .unwrap();
    let err =
        s.t.core
            .offers()
            .accept(o.id, vec![], d(2026, 12, 3))
            .unwrap_err();
    assert_eq!(
        messages(err),
        vec![(
            "introText".to_string(),
            "Unbekanntes Feld: {kunde.gibtesnicht}".to_string()
        )]
    );
    s.t.core
        .offers()
        .update_draft(o.id, input(&s, &o, "", None))
        .unwrap();
    // Ein nach dem Abschließen angelegtes Pflichtfeld muss vor der Annahme gefüllt sein.
    let pflicht = field(&s.t, CustomModel::Offer, "Freigabe", true);
    let err =
        s.t.core
            .offers()
            .accept(o.id, vec![], d(2026, 12, 3))
            .unwrap_err();
    assert_eq!(
        messages(err),
        vec![(
            format!("custom.{}", pflicht.id),
            "Pflichtfeld „Freigabe“ fehlt".to_string()
        )]
    );
    assert_eq!(
        s.t.core.offers().get(o.id).unwrap().status,
        billings_core::model::offer::OfferStatus::Open
    );
}
