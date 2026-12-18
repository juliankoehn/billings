mod common;

use billings_core::contact::ContactField;
use billings_core::contact::LinkChoice;
use billings_core::contact::memory::MemoryContacts;
use billings_core::error::CoreError;
use billings_core::model::crm::{Change, ChangeSource, CrmColor, CrmModel, CrmStatus};
use billings_core::model::custom::{CustomModel, CustomValue, CustomValues, FieldInput, FieldType};
use billings_core::model::customer::{CustomerInput, CustomerKind};
use billings_core::services::contact::{CustomerExtras, FieldDecision};
use common::*;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn person(first: &str, last: &str, company: Option<Uuid>) -> CustomerInput {
    CustomerInput {
        kind: CustomerKind::Person,
        first_name: first.into(),
        last_name: last.into(),
        company_id: company,
        street: "Gartenweg 3".into(),
        postal_code: "20095".into(),
        city: "Hamburg".into(),
        country: "DE".into(),
        ..Default::default()
    }
}

fn statuses(t: &TestCore, model: CrmModel) -> Vec<CrmStatus> {
    t.core.statuses().list(model).unwrap()
}

fn status_id(t: &TestCore, model: CrmModel, label: &str) -> Uuid {
    statuses(t, model)
        .into_iter()
        .find(|s| s.label == label)
        .unwrap_or_else(|| panic!("Status {label} fehlt"))
        .id
}

fn label_of(t: &TestCore, model: CrmModel, id: Option<Uuid>) -> String {
    let id = id.expect("Status fehlt");
    statuses(t, model)
        .into_iter()
        .find(|s| s.id == id)
        .unwrap()
        .label
}

fn changes(t: &TestCore, id: Uuid) -> Vec<Change> {
    t.core.customers().changes(id).unwrap()
}

fn rows<'a>(all: &'a [Change], field: &str) -> Vec<&'a Change> {
    all.iter().filter(|c| c.field == field).collect()
}

fn issue_for(t: &TestCore, customer: Uuid) {
    let inv = draft_with(
        t,
        customer,
        None,
        vec![line("Beratung", dec!(1), dec!(100), dec!(19))],
    );
    t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
}

#[test]
fn default_statuses_per_model() {
    let t = core();
    for model in [CrmModel::Company, CrmModel::Person] {
        let s = statuses(&t, model);
        let labels: Vec<_> = s.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(labels, ["Lead", "Interessent", "Kunde", "Inaktiv"]);
        let colors: Vec<_> = s.iter().map(|s| s.color).collect();
        assert_eq!(
            colors,
            [
                CrmColor::Gray,
                CrmColor::Blue,
                CrmColor::Green,
                CrmColor::Red
            ]
        );
        assert!(s.iter().all(|s| !s.archived && s.model == model));
        assert_eq!(
            t.core.statuses().after_first_invoice(model).unwrap(),
            Some(status_id(&t, model, "Kunde"))
        );
    }
    // Firmen- und Kontaktstatus sind getrennte Werte.
    assert_ne!(
        status_id(&t, CrmModel::Company, "Lead"),
        status_id(&t, CrmModel::Person, "Lead")
    );
}

#[test]
fn new_records_get_first_active_status_unless_given() {
    let t = core();
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    assert_eq!(label_of(&t, CrmModel::Company, c.status_id), "Lead");
    let p = t
        .core
        .customers()
        .create(person("Max", "Muster", None))
        .unwrap();
    assert_eq!(label_of(&t, CrmModel::Person, p.status_id), "Lead");

    let mut input = customer_input("Beta");
    input.status_id = Some(status_id(&t, CrmModel::Company, "Interessent"));
    let b = t.core.customers().create(input).unwrap();
    assert_eq!(label_of(&t, CrmModel::Company, b.status_id), "Interessent");

    t.core
        .statuses()
        .archive(status_id(&t, CrmModel::Company, "Lead"))
        .unwrap();
    let g = t.core.customers().create(customer_input("Gamma")).unwrap();
    assert_eq!(label_of(&t, CrmModel::Company, g.status_id), "Interessent");

    // Status des anderen Modells und archivierte Status sind nicht wählbar.
    let mut wrong = customer_input("Delta");
    wrong.status_id = Some(status_id(&t, CrmModel::Person, "Kunde"));
    assert!(matches!(
        t.core.customers().create(wrong),
        Err(CoreError::Validation(_))
    ));
    let mut archived = customer_input("Delta");
    archived.status_id = Some(status_id(&t, CrmModel::Company, "Lead"));
    assert!(matches!(
        t.core.customers().create(archived),
        Err(CoreError::Validation(_))
    ));
}

#[test]
fn update_without_status_keeps_it_and_kind_change_resets_it() {
    let t = core();
    let mut input = customer_input("ACME");
    input.status_id = Some(status_id(&t, CrmModel::Company, "Kunde"));
    let c = t.core.customers().create(input).unwrap();
    let mut edit = CustomerInput::from(&c);
    edit.city = "Hamburg".into();
    let c = t.core.customers().update(c.id, edit).unwrap();
    assert_eq!(label_of(&t, CrmModel::Company, c.status_id), "Kunde");

    // Die Oberfläche schickt den bisherigen (Firmen-)Status mit.
    let mut as_person = person("Hans", "Handel", None);
    as_person.status_id = c.status_id;
    let p = t.core.customers().update(c.id, as_person).unwrap();
    assert_eq!(label_of(&t, CrmModel::Person, p.status_id), "Lead");
}

#[test]
fn status_crud_and_reorder() {
    let t = core();
    let s = t.core.statuses();
    let vip = s
        .create(CrmModel::Company, "VIP".into(), CrmColor::Purple)
        .unwrap();
    assert_eq!(vip.position, 5);
    assert!(
        statuses(&t, CrmModel::Person)
            .iter()
            .all(|x| x.label != "VIP")
    );
    assert!(matches!(
        s.create(CrmModel::Company, " ".into(), CrmColor::Gray),
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        s.create(CrmModel::Company, "lead".into(), CrmColor::Gray),
        Err(CoreError::Validation(_))
    ));
    let vip = s
        .update(vip.id, "Top-Kunde".into(), CrmColor::Orange)
        .unwrap();
    assert_eq!(
        (vip.label.as_str(), vip.color),
        ("Top-Kunde", CrmColor::Orange)
    );

    let mut ids: Vec<Uuid> = statuses(&t, CrmModel::Company)
        .iter()
        .map(|x| x.id)
        .collect();
    ids.reverse();
    s.reorder(CrmModel::Company, ids.clone()).unwrap();
    let now: Vec<Uuid> = statuses(&t, CrmModel::Company)
        .iter()
        .map(|x| x.id)
        .collect();
    assert_eq!(now, ids);
    // Unvollständige Reihenfolge wird abgelehnt.
    assert!(s.reorder(CrmModel::Company, ids[1..].to_vec()).is_err());

    let archived = s.archive(vip.id).unwrap();
    assert!(archived.archived);
    assert!(!s.unarchive(vip.id).unwrap().archived);
}

#[test]
fn archived_status_stays_visible_and_used_status_cannot_be_deleted() {
    let t = core();
    let kunde = status_id(&t, CrmModel::Company, "Kunde");
    let mut input = customer_input("ACME");
    input.status_id = Some(kunde);
    let c = t.core.customers().create(input).unwrap();

    t.core.statuses().archive(kunde).unwrap();
    let c = t.core.customers().get(c.id).unwrap();
    assert_eq!(c.status_id, Some(kunde));
    assert!(
        statuses(&t, CrmModel::Company)
            .iter()
            .find(|s| s.id == kunde)
            .unwrap()
            .archived
    );
    // Unverändert gespeichert bleibt er erlaubt.
    let mut edit = CustomerInput::from(&c);
    edit.city = "Hamburg".into();
    edit.status_id = Some(kunde);
    t.core.customers().update(c.id, edit).unwrap();

    let err = t.core.statuses().delete(kunde).unwrap_err();
    assert!(matches!(err, CoreError::Validation(_)), "{err:?}");
    // Ein ungenutzter Status lässt sich löschen.
    let unused = status_id(&t, CrmModel::Company, "Inaktiv");
    t.core.statuses().delete(unused).unwrap();
    assert!(
        statuses(&t, CrmModel::Company)
            .iter()
            .all(|s| s.id != unused)
    );
}

#[test]
fn last_active_status_cannot_be_archived() {
    let t = core();
    let all = statuses(&t, CrmModel::Person);
    for s in &all[..3] {
        t.core.statuses().archive(s.id).unwrap();
    }
    assert!(t.core.statuses().archive(all[3].id).is_err());
}

#[test]
fn first_invoice_moves_lead_to_customer_status() {
    let t = issuable_core();
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    issue_for(&t, c.id);
    let after = t.core.customers().get(c.id).unwrap();
    assert_eq!(label_of(&t, CrmModel::Company, after.status_id), "Kunde");
    let log = changes(&t, c.id);
    let status = rows(&log, "status");
    assert_eq!(status.len(), 1);
    assert_eq!(
        (
            status[0].old_value.as_str(),
            status[0].new_value.as_str(),
            status[0].source
        ),
        ("Lead", "Kunde", ChangeSource::System)
    );
    // Zweite Rechnung: nichts mehr zu tun.
    issue_for(&t, c.id);
    assert_eq!(rows(&changes(&t, c.id), "status").len(), 1);
}

#[test]
fn invoice_keeps_status_behind_customer() {
    let t = issuable_core();
    let mut input = customer_input("ACME");
    input.status_id = Some(status_id(&t, CrmModel::Company, "Inaktiv"));
    let c = t.core.customers().create(input).unwrap();
    issue_for(&t, c.id);
    let after = t.core.customers().get(c.id).unwrap();
    assert_eq!(label_of(&t, CrmModel::Company, after.status_id), "Inaktiv");
}

#[test]
fn automation_per_model_and_switchable_off() {
    let t = issuable_core();
    let p = t
        .core
        .customers()
        .create(person("Paula", "Privat", None))
        .unwrap();
    issue_for(&t, p.id);
    let p = t.core.customers().get(p.id).unwrap();
    assert_eq!(label_of(&t, CrmModel::Person, p.status_id), "Kunde");

    t.core
        .statuses()
        .set_after_first_invoice(CrmModel::Company, None)
        .unwrap();
    assert_eq!(
        t.core
            .statuses()
            .after_first_invoice(CrmModel::Company)
            .unwrap(),
        None
    );
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    issue_for(&t, c.id);
    let c = t.core.customers().get(c.id).unwrap();
    assert_eq!(label_of(&t, CrmModel::Company, c.status_id), "Lead");

    // Ein Status des falschen Modells ist kein gültiges Ziel.
    assert!(
        t.core
            .statuses()
            .set_after_first_invoice(
                CrmModel::Company,
                Some(status_id(&t, CrmModel::Person, "Kunde"))
            )
            .is_err()
    );
    // Gespeicherte Einstellungen aus der Oberfläche ändern die Automatik nicht.
    let settings = t.core.settings().get().unwrap();
    t.core
        .statuses()
        .set_after_first_invoice(
            CrmModel::Company,
            Some(status_id(&t, CrmModel::Company, "Interessent")),
        )
        .unwrap();
    t.core.settings().save(settings).unwrap();
    assert_eq!(
        t.core
            .statuses()
            .after_first_invoice(CrmModel::Company)
            .unwrap(),
        Some(status_id(&t, CrmModel::Company, "Interessent"))
    );
}

#[test]
fn tags_are_set_and_logged() {
    let t = core();
    let tags = t.core.tags();
    let a = tags.create("Messe".into(), CrmColor::Teal).unwrap();
    let b = tags.create("Newsletter".into(), CrmColor::Yellow).unwrap();
    assert!(matches!(
        tags.create("messe".into(), CrmColor::Gray),
        Err(CoreError::Validation(_))
    ));
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    assert!(c.tag_ids.is_empty());

    let c2 = tags.set_tags(c.id, vec![b.id, a.id]).unwrap();
    assert_eq!(c2.tag_ids, vec![a.id, b.id]);
    let c2 = tags.set_tags(c.id, vec![b.id]).unwrap();
    assert_eq!(c2.tag_ids, vec![b.id]);
    // Unverändert: kein Eintrag.
    tags.set_tags(c.id, vec![b.id]).unwrap();

    let log = changes(&t, c.id);
    let tag_rows = rows(&log, "tags");
    assert_eq!(tag_rows.len(), 2);
    // Neueste zuerst.
    assert_eq!(
        (
            tag_rows[0].old_value.as_str(),
            tag_rows[0].new_value.as_str()
        ),
        ("Messe, Newsletter", "Newsletter")
    );
    assert_eq!(
        (
            tag_rows[1].old_value.as_str(),
            tag_rows[1].new_value.as_str(),
            tag_rows[1].source
        ),
        ("", "Messe, Newsletter", ChangeSource::Manual)
    );

    // Archivierte Tags bleiben am Datensatz, sind aber nicht neu zuweisbar.
    tags.archive(b.id).unwrap();
    assert_eq!(t.core.customers().get(c.id).unwrap().tag_ids, vec![b.id]);
    tags.set_tags(c.id, vec![b.id]).unwrap();
    let d = t.core.customers().create(customer_input("Beta")).unwrap();
    assert!(tags.set_tags(d.id, vec![b.id]).is_err());
    let renamed = tags
        .update(a.id, "Messe 2027".into(), CrmColor::Blue)
        .unwrap();
    assert_eq!(renamed.label, "Messe 2027");
    assert!(
        tags.list()
            .unwrap()
            .iter()
            .any(|x| x.id == b.id && x.archived)
    );
}

#[test]
fn create_logs_once_and_update_logs_one_row_per_field() {
    let t = core();
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    let log = changes(&t, c.id);
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].field, "created");
    assert_eq!(log[0].source, ChangeSource::Manual);

    let mut edit = CustomerInput::from(&c);
    edit.city = "Hamburg".into();
    t.core.customers().update(c.id, edit.clone()).unwrap();
    let log = changes(&t, c.id);
    assert_eq!(log.len(), 2);
    assert_eq!(
        (
            log[0].field.as_str(),
            log[0].old_value.as_str(),
            log[0].new_value.as_str(),
            log[0].source
        ),
        ("city", "Berlin", "Hamburg", ChangeSource::Manual)
    );
    // Speichern ohne Änderung schreibt nichts.
    t.core.customers().update(c.id, edit.clone()).unwrap();
    assert_eq!(changes(&t, c.id).len(), 2);

    // Status wechselt: Beschriftung im Protokoll.
    edit.status_id = Some(status_id(&t, CrmModel::Company, "Interessent"));
    t.core.customers().update(c.id, edit).unwrap();
    let log = changes(&t, c.id);
    assert_eq!(
        (
            log[0].field.as_str(),
            log[0].old_value.as_str(),
            log[0].new_value.as_str()
        ),
        ("status", "Lead", "Interessent")
    );
}

#[test]
fn custom_field_changes_are_logged_with_display_text() {
    let t = core();
    let field = t
        .core
        .custom_fields()
        .create_field(
            CustomModel::Company,
            FieldInput {
                label: "Branche".into(),
                key: None,
                field_type: FieldType::Select,
                required: false,
                options: vec![billings_core::model::custom::FieldOption {
                    id: "handel".into(),
                    label: "Handel".into(),
                    hidden: false,
                }],
                link_model: None,
                show_on_documents: false,
                applies_to: None,
            },
        )
        .unwrap();
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    let mut edit = CustomerInput::from(&c);
    edit.custom = Some(CustomValues::from([(
        field.id.to_string(),
        CustomValue::Option("handel".into()),
    )]));
    t.core.customers().update(c.id, edit).unwrap();
    let log = changes(&t, c.id);
    assert_eq!(log.len(), 2);
    assert_eq!(log[0].field, format!("custom:{}", field.id));
    assert_eq!(
        (log[0].old_value.as_str(), log[0].new_value.as_str()),
        ("", "Handel")
    );
}

#[test]
fn addressbook_resolve_is_logged_as_addressbook() {
    let t = core();
    let s = MemoryContacts::new(
        "memory",
        vec![contact_sample("c-1", "Beispiel GmbH", "Kiel")],
    );
    let c = t
        .core
        .contacts()
        .create_customer(&s, "c-1", LinkChoice::default(), CustomerExtras::default())
        .unwrap();
    let log = changes(&t, c.id);
    assert_eq!(log.len(), 1);
    assert_eq!(
        (log[0].field.as_str(), log[0].source),
        ("created", ChangeSource::Addressbook)
    );

    s.set(contact_sample("c-1", "Beispiel GmbH", "Hamburg"));
    t.core
        .contacts()
        .resolve(
            c.id,
            &s,
            vec![FieldDecision {
                field: ContactField::City,
                take: true,
            }],
        )
        .unwrap();
    let log = changes(&t, c.id);
    assert_eq!(log.len(), 2);
    assert_eq!(
        (
            log[0].field.as_str(),
            log[0].old_value.as_str(),
            log[0].new_value.as_str(),
            log[0].source
        ),
        ("city", "Kiel", "Hamburg", ChangeSource::Addressbook)
    );
}

#[test]
fn deleting_company_logs_detached_contacts_as_system() {
    let t = core();
    let acme = t.core.customers().create(customer_input("ACME")).unwrap();
    let max = t
        .core
        .customers()
        .create(person("Max", "Muster", Some(acme.id)))
        .unwrap();
    t.core.customers().delete(acme.id).unwrap();
    let log = changes(&t, max.id);
    let company = rows(&log, "companyId");
    assert_eq!(company.len(), 1);
    assert_eq!(
        (
            company[0].old_value.as_str(),
            company[0].new_value.as_str(),
            company[0].source
        ),
        ("ACME", "", ChangeSource::System)
    );
}

#[test]
fn set_status_changes_only_the_status_and_logs_it_manually() {
    let t = core();
    let c = t.core.customers().create(customer_input("ACME")).unwrap();
    let kunde = status_id(&t, CrmModel::Company, "Kunde");
    // Eine Änderung nach dem Laden der Seite darf nicht überschrieben werden.
    let mut input = customer_input("ACME");
    input.city = "Kiel".into();
    t.core.customers().update(c.id, input).unwrap();

    let after = t.core.customers().set_status(c.id, kunde).unwrap();
    assert_eq!(after.status_id, Some(kunde));
    assert_eq!(after.city, "Kiel");
    let log = changes(&t, c.id);
    let status_rows = rows(&log, "status");
    assert_eq!(status_rows.len(), 1);
    assert_eq!(status_rows[0].source, ChangeSource::Manual);
    assert_eq!(status_rows[0].new_value, "Kunde");
    assert_eq!(rows(&log, "city").len(), 1, "keine zurückgesetzten Felder");

    // Unverändert: kein Eintrag.
    t.core.customers().set_status(c.id, kunde).unwrap();
    assert_eq!(rows(&changes(&t, c.id), "status").len(), 1);

    // Fremdes Modell oder archiviert: abgelehnt.
    let lead_person = status_id(&t, CrmModel::Person, "Lead");
    assert!(matches!(
        t.core.customers().set_status(c.id, lead_person),
        Err(CoreError::Validation(_))
    ));
    let inaktiv = status_id(&t, CrmModel::Company, "Inaktiv");
    t.core.statuses().archive(inaktiv).unwrap();
    assert!(t.core.customers().set_status(c.id, inaktiv).is_err());
    assert!(matches!(
        t.core.customers().set_status(Uuid::now_v7(), kunde),
        Err(CoreError::NotFound)
    ));
}

#[test]
fn set_status_works_on_linked_contact_with_pending_addressbook_change() {
    let t = core();
    let s = MemoryContacts::new(
        "memory",
        vec![contact_sample("c-1", "Beispiel GmbH", "Kiel")],
    );
    let c = t
        .core
        .contacts()
        .create_customer(&s, "c-1", LinkChoice::default(), CustomerExtras::default())
        .unwrap();
    s.set(contact_sample("c-1", "Beispiel GmbH", "Hamburg"));
    let kunde = status_id(&t, CrmModel::Company, "Kunde");
    let after = t.core.customers().set_status(c.id, kunde).unwrap();
    assert_eq!(after.status_id, Some(kunde));
    assert_eq!(after.city, "Kiel");
}
