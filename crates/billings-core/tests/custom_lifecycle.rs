mod common;

use billings_core::error::CoreError;
use billings_core::model::custom::{
    CustomField, CustomModel, CustomValue, CustomValues, FieldInput, FieldOption, FieldPatch,
    FieldStatus, FieldType, Revision, RevisionKind,
};
use rust_decimal_macros::dec;
use uuid::Uuid;

fn field(t: &common::TestCore, label: &str, field_type: FieldType) -> CustomField {
    field_opts(t, label, field_type, Vec::new())
}

fn field_opts(
    t: &common::TestCore,
    label: &str,
    field_type: FieldType,
    options: Vec<FieldOption>,
) -> CustomField {
    t.core
        .custom_fields()
        .create_field(
            CustomModel::Customer,
            FieldInput {
                label: label.into(),
                key: None,
                field_type,
                required: false,
                options,
                link_model: None,
                show_on_documents: false,
                applies_to: None,
            },
        )
        .unwrap()
}

fn opt(id: &str, label: &str) -> FieldOption {
    FieldOption {
        id: id.into(),
        label: label.into(),
        hidden: false,
    }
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

fn customer_with(t: &common::TestCore, name: &str, f: &CustomField, v: CustomValue) -> Uuid {
    let custom: CustomValues = [(f.id.to_string(), v)].into_iter().collect();
    t.core
        .customers()
        .create(billings_core::model::customer::CustomerInput {
            custom: Some(custom),
            ..common::customer_input(name)
        })
        .unwrap()
        .id
}

fn message(e: CoreError) -> String {
    match e {
        CoreError::Validation(i) => i[0].message.clone(),
        other => panic!("keine Validierung: {other:?}"),
    }
}

fn raw_conn(t: &common::TestCore) -> rusqlite::Connection {
    rusqlite::Connection::open(t.core.db_path()).unwrap()
}

fn ext_columns(t: &common::TestCore) -> Vec<String> {
    let conn = raw_conn(t);
    let mut stmt = conn.prepare("PRAGMA table_info(\"customers_x\")").unwrap();
    stmt.query_map([], |r| r.get::<_, String>(1))
        .unwrap()
        .map(|r| r.unwrap())
        .collect()
}

fn latest(t: &common::TestCore) -> Revision {
    t.core.custom_fields().revisions().unwrap().remove(0)
}

fn revision(t: &common::TestCore, nr: u32) -> Revision {
    t.core
        .custom_fields()
        .revisions()
        .unwrap()
        .into_iter()
        .find(|r| r.nr == nr)
        .unwrap()
}

#[test]
fn archive_hides_but_keeps_data() {
    let t = common::core();
    let cf = t.core.custom_fields();
    let f = field(&t, "Branche", FieldType::Text);
    let c = customer_with(&t, "Beispiel GmbH", &f, CustomValue::Text("IT".into()));

    let archived = cf.archive_field(f.id).unwrap();
    assert_eq!(archived.status, FieldStatus::Archived);
    assert!(cf.values(CustomModel::Customer, c).unwrap().is_empty());
    assert!(ext_columns(&t).contains(&f.column));
    assert_eq!(latest(&t).kind, RevisionKind::FieldArchived);
    // zweimal archivieren geht nicht
    assert!(matches!(
        cf.archive_field(f.id),
        Err(CoreError::Validation(_))
    ));

    let restored = cf.restore_field(f.id).unwrap();
    assert_eq!(restored.status, FieldStatus::Active);
    assert_eq!(
        cf.values(CustomModel::Customer, c).unwrap()[&f.id.to_string()],
        CustomValue::Text("IT".into())
    );
    assert_eq!(latest(&t).kind, RevisionKind::FieldRestored);
    assert!(matches!(
        cf.restore_field(f.id),
        Err(CoreError::Validation(_))
    ));
}

#[test]
fn delete_requires_archived_and_makes_backup() {
    let t = common::core();
    let cf = t.core.custom_fields();
    let f = field(&t, "Branche", FieldType::Text);
    customer_with(&t, "Beispiel GmbH", &f, CustomValue::Text("IT".into()));

    let e = cf.delete_field(f.id).unwrap_err();
    assert_eq!(
        message(e),
        "Nur archivierte oder beschädigte Felder lassen sich endgültig löschen"
    );
    assert!(!t.dir.path().join("backups").exists());

    cf.archive_field(f.id).unwrap();
    let rev = cf.delete_field(f.id).unwrap();
    assert_eq!(rev.kind, RevisionKind::FieldDeleted);
    assert!(!rev.undoable);
    let backup = rev.backup.clone().expect("Sicherung vermerkt");
    assert!(backup.starts_with("vor-feldaenderung-"), "{backup}");
    assert!(backup.ends_with(".sqlite3"), "{backup}");
    assert!(t.dir.path().join("backups").join(&backup).exists());
    assert!(!ext_columns(&t).contains(&f.column));
    assert!(cf.fields(CustomModel::Customer).unwrap().is_empty());
    // die Sicherung enthält das Feld noch
    let saved = rusqlite::Connection::open(t.dir.path().join("backups").join(&backup)).unwrap();
    let n: i64 = saved
        .query_row(
            "SELECT COUNT(*) FROM custom_fields WHERE id = ?1",
            [f.id.to_string()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 1);
    // endgültiges Löschen lässt sich nicht zurücknehmen
    assert!(matches!(cf.undo(rev.nr), Err(CoreError::Validation(_))));
}

#[test]
fn type_change_text_to_number_reports_failures() {
    let t = common::core();
    let cf = t.core.custom_fields();
    let f = field(&t, "Menge", FieldType::Text);
    let a = customer_with(&t, "A", &f, CustomValue::Text("12".into()));
    let b = customer_with(&t, "B", &f, CustomValue::Text("1,5".into()));
    let c = customer_with(&t, "C", &f, CustomValue::Text("abc".into()));

    let preview = cf.type_change_preview(f.id, FieldType::Number).unwrap();
    assert_eq!(preview.total, 3);
    let failed: Vec<(Uuid, String)> = preview
        .failures
        .iter()
        .map(|x| (x.record_id, x.value.clone()))
        .collect();
    assert_eq!(failed, vec![(c, "abc".to_string())]);
    // die Vorschau ändert nichts
    assert_eq!(cf.fields(CustomModel::Customer).unwrap()[0], f);

    let changed = cf.change_type(f.id, FieldType::Number).unwrap();
    assert_eq!(changed.field_type, FieldType::Number);
    assert_ne!(changed.column, f.column);
    let cols = ext_columns(&t);
    assert!(cols.contains(&changed.column));
    assert!(!cols.contains(&f.column));
    let key = f.id.to_string();
    assert_eq!(
        cf.values(CustomModel::Customer, a).unwrap()[&key],
        CustomValue::Number(dec!(12))
    );
    assert_eq!(
        cf.values(CustomModel::Customer, b).unwrap()[&key],
        CustomValue::Number(dec!(1.5))
    );
    assert!(cf.values(CustomModel::Customer, c).unwrap().is_empty());

    let rev = latest(&t);
    assert_eq!(rev.kind, RevisionKind::FieldTypeChanged);
    assert!(!rev.undoable);
    let backup = rev.backup.expect("Sicherung vermerkt");
    assert!(t.dir.path().join("backups").join(backup).exists());
}

#[test]
fn type_change_text_to_select_builds_options() {
    let t = common::core();
    let cf = t.core.custom_fields();
    let f = field(&t, "Stufe", FieldType::Text);
    let a = customer_with(&t, "A", &f, CustomValue::Text("Gold".into()));
    let b = customer_with(&t, "B", &f, CustomValue::Text("Silber".into()));
    customer_with(&t, "C", &f, CustomValue::Text("Gold".into()));

    let changed = cf.change_type(f.id, FieldType::Select).unwrap();
    let labels: Vec<&str> = changed.options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(labels, vec!["Gold", "Silber"]);
    let id_of = |label: &str| {
        changed
            .options
            .iter()
            .find(|o| o.label == label)
            .unwrap()
            .id
            .clone()
    };
    let key = f.id.to_string();
    assert_eq!(
        cf.values(CustomModel::Customer, a).unwrap()[&key],
        CustomValue::Option(id_of("Gold"))
    );
    assert_eq!(
        cf.values(CustomModel::Customer, b).unwrap()[&key],
        CustomValue::Option(id_of("Silber"))
    );

    // Auswahl → Text ergibt die Beschriftung
    let back = cf.change_type(f.id, FieldType::Text).unwrap();
    assert!(back.options.is_empty());
    assert_eq!(
        cf.values(CustomModel::Customer, a).unwrap()[&key],
        CustomValue::Text("Gold".into())
    );
}

#[test]
fn type_change_date_and_bool_to_text_and_text_to_date() {
    let t = common::core();
    let cf = t.core.custom_fields();
    let flag = field(&t, "Aktiv", FieldType::Boolean);
    let a = customer_with(&t, "A", &flag, CustomValue::Bool(true));
    cf.change_type(flag.id, FieldType::Text).unwrap();
    assert_eq!(
        cf.values(CustomModel::Customer, a).unwrap()[&flag.id.to_string()],
        CustomValue::Text("Ja".into())
    );

    let seit = field(&t, "Seit", FieldType::Text);
    let b = customer_with(&t, "B", &seit, CustomValue::Text("03.02.2026".into()));
    let c = customer_with(&t, "C", &seit, CustomValue::Text("2026-05-01".into()));
    let preview = cf.type_change_preview(seit.id, FieldType::Date).unwrap();
    assert_eq!(preview.total, 2);
    assert!(preview.failures.is_empty());
    cf.change_type(seit.id, FieldType::Date).unwrap();
    let key = seit.id.to_string();
    assert_eq!(
        cf.values(CustomModel::Customer, b).unwrap()[&key],
        CustomValue::Date(common::d(2026, 2, 3))
    );
    assert_eq!(
        cf.values(CustomModel::Customer, c).unwrap()[&key],
        CustomValue::Date(common::d(2026, 5, 1))
    );
    cf.change_type(seit.id, FieldType::Text).unwrap();
    assert_eq!(
        cf.values(CustomModel::Customer, b).unwrap()[&key],
        CustomValue::Text("03.02.2026".into())
    );
}

#[test]
fn type_change_to_select_without_values_rejected() {
    let t = common::core();
    let cf = t.core.custom_fields();
    let f = field(&t, "Stufe", FieldType::Text);
    let e = cf.type_change_preview(f.id, FieldType::Select).unwrap_err();
    assert_eq!(
        message(e),
        "Ohne vorhandene Werte entstehen keine Optionen – lege das Feld neu als Auswahl an"
    );
    let e = cf.change_type(f.id, FieldType::Select).unwrap_err();
    assert!(message(e).contains("keine Optionen"));
    assert!(!t.dir.path().join("backups").exists());
    assert_eq!(cf.fields(CustomModel::Customer).unwrap()[0], f);

    // mit einem Wert klappt es, und das Feld bleibt danach änderbar
    customer_with(&t, "A", &f, CustomValue::Text("Gold".into()));
    let changed = cf.change_type(f.id, FieldType::Select).unwrap();
    let mut p = patch_of(&changed);
    p.label = "Rang".into();
    assert_eq!(cf.update_field(f.id, p).unwrap().label, "Rang");
}

#[test]
fn incompatible_type_change_rejected() {
    let t = common::core();
    let cf = t.core.custom_fields();
    let f = field(&t, "Seit", FieldType::Date);
    assert!(matches!(
        cf.type_change_preview(f.id, FieldType::Boolean),
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        cf.change_type(f.id, FieldType::Boolean),
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        cf.change_type(f.id, FieldType::Date),
        Err(CoreError::Validation(_))
    ));
    // keine Sicherung für abgelehnte Änderungen
    assert!(!t.dir.path().join("backups").exists());
    assert_eq!(cf.fields(CustomModel::Customer).unwrap()[0], f);
}

#[test]
fn removing_used_option_is_rejected() {
    let t = common::core();
    let cf = t.core.custom_fields();
    let f = field_opts(
        &t,
        "Stufe",
        FieldType::Select,
        vec![opt("a", "Alpha"), opt("b", "Beta"), opt("c", "Gamma")],
    );
    customer_with(&t, "A", &f, CustomValue::Option("a".into()));
    let multi = field_opts(
        &t,
        "Tags",
        FieldType::MultiSelect,
        vec![opt("x", "Ix"), opt("y", "Ypsilon")],
    );
    customer_with(
        &t,
        "B",
        &multi,
        CustomValue::Options(vec!["x".into(), "y".into()]),
    );

    let mut p = patch_of(&f);
    p.options.retain(|o| o.id != "a");
    let e = cf.update_field(f.id, p).unwrap_err();
    assert_eq!(
        message(e),
        "Option „Alpha“ wird von 1 Datensätzen verwendet – blende sie stattdessen aus"
    );

    let mut p = patch_of(&multi);
    p.options.retain(|o| o.id != "y");
    let e = cf.update_field(multi.id, p).unwrap_err();
    assert!(message(e).contains("wird von 1 Datensätzen verwendet"));

    // ausblenden ist erlaubt, unbenutzte Optionen dürfen weg
    let mut p = patch_of(&f);
    p.options[0].hidden = true;
    p.options.retain(|o| o.id != "c");
    let updated = cf.update_field(f.id, p).unwrap();
    assert!(updated.options[0].hidden);
    assert_eq!(updated.options.len(), 2);
}

#[test]
fn key_change_rewrites_templates_and_drafts_not_issued() {
    let t = common::issuable_core();
    let cf = t.core.custom_fields();
    let f = field(&t, "Branche", FieldType::Text);
    let mut s = t.core.settings().get().unwrap();
    s.intro_text = "Branche: {kunde.branche}".into();
    s.offer_closing_text = "Gruß an {kunde.branche}".into();
    t.core.settings().save(s).unwrap();

    let customer = t
        .core
        .customers()
        .create(common::customer_input("Beispiel GmbH"))
        .unwrap();
    let lines = vec![common::line("Arbeit", dec!(1), dec!(100), dec!(19))];
    let issued = common::draft_with(&t, customer.id, None, lines.clone());
    let mut input = common::draft_input(&issued, lines.clone());
    input.intro_text = "Für {kunde.branche}".into();
    t.core.invoices().update_draft(issued.id, input).unwrap();
    t.core
        .invoices()
        .issue(issued.id, common::d(2026, 12, 1))
        .unwrap();

    let draft = common::draft_with(&t, customer.id, None, lines.clone());
    let mut input = common::draft_input(&draft, lines);
    input.intro_text = "Für {kunde.branche}".into();
    input.closing_text = "{kunde.branche} und {kunde.branche}".into();
    t.core.invoices().update_draft(draft.id, input).unwrap();

    let offer = t
        .core
        .offers()
        .create_draft(customer.id, common::d(2026, 12, 1))
        .unwrap();
    let mut oi = common::offer_setup::offer_input(&offer, Vec::new(), Vec::new());
    oi.intro_text = "Angebot für {kunde.branche}".into();
    t.core.offers().update_draft(offer.id, oi).unwrap();

    let mut p = patch_of(&f);
    p.key = "sektor".into();
    cf.update_field(f.id, p).unwrap();

    let s = t.core.settings().get().unwrap();
    assert_eq!(s.intro_text, "Branche: {kunde.sektor}");
    assert_eq!(s.offer_closing_text, "Gruß an {kunde.sektor}");
    let d = t.core.invoices().get(draft.id).unwrap();
    assert_eq!(d.intro_text, "Für {kunde.sektor}");
    assert_eq!(d.closing_text, "{kunde.sektor} und {kunde.sektor}");
    assert_eq!(
        t.core.offers().get(offer.id).unwrap().intro_text,
        "Angebot für {kunde.sektor}"
    );
    assert_eq!(
        t.core.invoices().get(issued.id).unwrap().intro_text,
        "Für {kunde.branche}"
    );
}

#[test]
fn undo_latest_revision_only() {
    let t = common::core();
    let cf = t.core.custom_fields();
    let f = field(&t, "A", FieldType::Text);
    let created = latest(&t);
    assert!(created.undoable);

    let mut p = patch_of(&f);
    p.label = "B".into();
    cf.update_field(f.id, p.clone()).unwrap();
    let ab = latest(&t);
    p.label = "C".into();
    cf.update_field(f.id, p).unwrap();
    let bc = latest(&t);
    assert!(!revision(&t, created.nr).undoable);
    assert!(!revision(&t, ab.nr).undoable);
    assert!(bc.undoable);

    let e = cf.undo(ab.nr).unwrap_err();
    assert_eq!(
        message(e),
        "Nur die jüngste Änderung eines Felds lässt sich zurücknehmen"
    );

    let undone = cf.undo(bc.nr).unwrap();
    assert!(undone.nr > bc.nr);
    assert_eq!(undone.kind, RevisionKind::FieldRenamed);
    assert_eq!(cf.fields(CustomModel::Customer).unwrap()[0].label, "B");

    // Anlegen zurücknehmen archiviert
    let g = field(&t, "Neu", FieldType::Text);
    let g_created = latest(&t);
    let undone = cf.undo(g_created.nr).unwrap();
    assert_eq!(undone.kind, RevisionKind::FieldArchived);
    let g_now = cf
        .fields(CustomModel::Customer)
        .unwrap()
        .into_iter()
        .find(|x| x.id == g.id)
        .unwrap();
    assert_eq!(g_now.status, FieldStatus::Archived);
    // Archivieren zurücknehmen stellt wieder her
    let restored = cf.undo(undone.nr).unwrap();
    assert_eq!(restored.kind, RevisionKind::FieldRestored);
    assert_eq!(
        cf.fields(CustomModel::Customer).unwrap()[1].status,
        FieldStatus::Active
    );
}

#[test]
fn undo_reorder_restores_previous_order() {
    let t = common::core();
    let cf = t.core.custom_fields();
    let a = field(&t, "A", FieldType::Text);
    let b = field(&t, "B", FieldType::Text);
    let before_count = cf.revisions().unwrap().len();
    // unveränderte Reihenfolge schreibt keine Revision
    cf.reorder(CustomModel::Customer, vec![a.id, b.id]).unwrap();
    assert_eq!(cf.revisions().unwrap().len(), before_count);

    cf.reorder(CustomModel::Customer, vec![b.id, a.id]).unwrap();
    let rev = latest(&t);
    assert_eq!(rev.kind, RevisionKind::FieldReordered);
    assert!(rev.undoable);
    // eine spätere Änderung eines Felds dieses Modells sperrt das Zurücknehmen
    let mut p = patch_of(&a);
    p.label = "A2".into();
    cf.update_field(a.id, p.clone()).unwrap();
    assert!(!revision(&t, rev.nr).undoable);
    let rename = latest(&t);
    cf.undo(rename.nr).unwrap();
    assert!(matches!(cf.undo(rev.nr), Err(CoreError::Validation(_))));

    cf.reorder(CustomModel::Customer, vec![a.id, b.id]).unwrap();
    let rev = latest(&t);
    let undone = cf.undo(rev.nr).unwrap();
    assert_eq!(undone.kind, RevisionKind::FieldReordered);
    let ids: Vec<Uuid> = cf
        .fields(CustomModel::Customer)
        .unwrap()
        .iter()
        .map(|f| f.id)
        .collect();
    assert_eq!(ids, vec![b.id, a.id]);
}

#[test]
fn undo_refused_when_state_differs() {
    let t = common::core();
    let cf = t.core.custom_fields();
    let f = field(&t, "Menge", FieldType::Text);
    let mut p = patch_of(&f);
    p.label = "Anzahl".into();
    cf.update_field(f.id, p).unwrap();
    let rename = latest(&t);
    cf.change_type(f.id, FieldType::Number).unwrap();
    assert!(!revision(&t, rename.nr).undoable);
    assert!(matches!(cf.undo(rename.nr), Err(CoreError::Validation(_))));
    let typed = latest(&t);
    let e = cf.undo(typed.nr).unwrap_err();
    assert!(message(e).contains("nicht zurücknehmen"));

    // Zustand von außen verändert: Revision ist die jüngste, passt aber nicht mehr
    let g = field(&t, "Ort", FieldType::Text);
    let created = latest(&t);
    raw_conn(&t)
        .execute(
            "UPDATE custom_fields SET label = 'Anders' WHERE id = ?1",
            [g.id.to_string()],
        )
        .unwrap();
    assert!(!revision(&t, created.nr).undoable);
    let e = cf.undo(created.nr).unwrap_err();
    assert!(message(e).contains("seitdem"), "Meldung erklärt den Grund");
}

#[test]
fn usage_lists_templates_drafts_and_records() {
    let t = common::core();
    let cf = t.core.custom_fields();
    let f = field(&t, "Branche", FieldType::Text);
    let other = field(&t, "Ort", FieldType::Text);
    customer_with(&t, "A", &f, CustomValue::Text("IT".into()));
    customer_with(&t, "B", &f, CustomValue::Text("Bau".into()));
    customer_with(&t, "C", &other, CustomValue::Text("Köln".into()));

    let mut s = t.core.settings().get().unwrap();
    s.offer_intro_text = "Hallo {kunde.branche}".into();
    s.confirmation_intro_text = "{kunde.branche}".into();
    t.core.settings().save(s).unwrap();

    let customer = t
        .core
        .customers()
        .create(common::customer_input("Beispiel GmbH"))
        .unwrap();
    let draft = common::draft_with(&t, customer.id, None, Vec::new());
    let mut input = common::draft_input(&draft, Vec::new());
    input.closing_text = "Gruß {kunde.branche}".into();
    t.core.invoices().update_draft(draft.id, input).unwrap();
    // ein Entwurf ohne Platzhalter zählt nicht
    common::draft_with(&t, customer.id, None, Vec::new());
    let offer = t
        .core
        .offers()
        .create_draft(customer.id, common::d(2026, 12, 1))
        .unwrap();
    let mut oi = common::offer_setup::offer_input(&offer, Vec::new(), Vec::new());
    oi.intro_text = "{kunde.branche}".into();
    t.core.offers().update_draft(offer.id, oi).unwrap();

    raw_conn(&t)
        .execute(
            "INSERT INTO list_views (list, columns) VALUES ('customers', ?1)",
            [format!("[\"name\",\"custom.{}\"]", f.id)],
        )
        .unwrap();

    let usage = cf.usage(f.id).unwrap();
    assert_eq!(usage.records, 2);
    assert_eq!(
        usage.templates,
        vec![
            "Angebot: Einleitungstext".to_string(),
            "Auftragsbestätigung: Einleitungstext".to_string()
        ]
    );
    assert_eq!(
        usage.drafts,
        vec![
            "Rechnungsentwurf für Beispiel GmbH".to_string(),
            "Angebotsentwurf für Beispiel GmbH".to_string()
        ]
    );
    assert_eq!(usage.list_views, 1);

    let none = cf.usage(other.id).unwrap();
    assert_eq!(none.records, 1);
    assert!(none.templates.is_empty());
    assert!(none.drafts.is_empty());
    assert_eq!(none.list_views, 0);
}

#[test]
fn unknown_revision_rows_are_skipped_and_block_older_undo() {
    let t = common::core();
    let cf = t.core.custom_fields();
    field(&t, "A", FieldType::Text);
    let created = latest(&t);
    assert!(created.undoable);
    // Revision einer neueren Billings-Version mit unbekannter Art bzw. unbekanntem Modell.
    let conn = raw_conn(&t);
    for (kind, model) in [("fieldTeleported", "customer"), ("fieldCreated", "vertrag")] {
        conn.execute(
            "INSERT INTO custom_schema_revisions (at, kind, model, field_id) \
             VALUES ('2026-12-17T10:00:00Z', ?1, ?2, ?3)",
            rusqlite::params![kind, model, Uuid::nil().to_string()],
        )
        .unwrap();
    }
    drop(conn);
    let revs = cf.revisions().unwrap();
    assert_eq!(
        revs.iter().map(|r| r.nr).collect::<Vec<_>>(),
        vec![created.nr]
    );
    // Was eine neuere Version danach geändert hat, ist unbekannt: nicht mehr zurücknehmbar.
    assert!(!revs[0].undoable);
    assert!(cf.undo(created.nr).is_err());
}

fn keyed(t: &common::TestCore, model: CustomModel, key: &str) -> CustomField {
    t.core
        .custom_fields()
        .create_field(
            model,
            FieldInput {
                label: "Region".into(),
                key: Some(key.into()),
                field_type: FieldType::Text,
                required: false,
                options: Vec::new(),
                link_model: None,
                show_on_documents: false,
                applies_to: None,
            },
        )
        .unwrap()
}

fn rename_key(t: &common::TestCore, f: &CustomField, key: &str) {
    let mut p = patch_of(f);
    p.key = key.into();
    t.core.custom_fields().update_field(f.id, p).unwrap();
}

/// `between`: Text nach dem Umbenennen des ersten Felds. `{ansprechpartner.…}` liefern nur
/// Kontaktfelder: Das Firmenfeld hält ihn nicht fest.
fn split_pair_texts(first: CustomModel, second: CustomModel, between: &str) {
    let t = common::core();
    let a = keyed(&t, first, "region");
    let b = keyed(&t, second, "region");
    let mut s = t.core.settings().get().unwrap();
    s.intro_text = "{kunde.region} / {ansprechpartner.region}".into();
    t.core.settings().save(s).unwrap();

    rename_key(&t, &a, "gebiet");
    assert_eq!(
        t.core.settings().get().unwrap().intro_text,
        between,
        "das andere Feld nutzt den alten Schlüssel noch"
    );

    rename_key(&t, &b, "gebiet");
    assert_eq!(
        t.core.settings().get().unwrap().intro_text,
        "{kunde.gebiet} / {ansprechpartner.gebiet}",
        "alter Schlüssel ist jetzt frei"
    );
}

#[test]
fn renaming_company_field_of_split_pair_keeps_shared_placeholders() {
    split_pair_texts(
        CustomModel::Company,
        CustomModel::Person,
        "{kunde.region} / {ansprechpartner.region}",
    );
}

#[test]
fn renaming_person_field_of_split_pair_keeps_shared_placeholders() {
    split_pair_texts(
        CustomModel::Person,
        CustomModel::Company,
        "{kunde.region} / {ansprechpartner.gebiet}",
    );
}

#[test]
fn archived_twin_does_not_block_rewrite() {
    let t = common::core();
    let a = keyed(&t, CustomModel::Company, "region");
    let b = keyed(&t, CustomModel::Person, "region");
    t.core.custom_fields().archive_field(b.id).unwrap();
    let mut s = t.core.settings().get().unwrap();
    s.intro_text = "{kunde.region}".into();
    t.core.settings().save(s).unwrap();
    rename_key(&t, &a, "gebiet");
    assert_eq!(
        t.core.settings().get().unwrap().intro_text,
        "{kunde.gebiet}"
    );
}
