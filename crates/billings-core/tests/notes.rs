mod common;

use billings_core::error::CoreError;
use billings_core::model::custom::{CustomModel, CustomValue, CustomValues, FieldInput, FieldType};
use billings_core::model::note::{NoteEntity, NoteFilter, NoteInput, NoteLink};
use billings_core::model::project::ProjectInput;
use chrono::{TimeZone, Utc};
use common::*;
use uuid::Uuid;

fn company(t: &TestCore, name: &str) -> Uuid {
    t.core.customers().create(customer_input(name)).unwrap().id
}

fn project(t: &TestCore, customer: Uuid) -> Uuid {
    t.core
        .projects()
        .create(ProjectInput {
            customer_id: customer,
            name: "Relaunch".into(),
            ..Default::default()
        })
        .unwrap()
        .id
}

fn link(entity: NoteEntity, id: Uuid) -> NoteLink {
    NoteLink {
        entity,
        entity_id: id,
    }
}

fn note(title: &str, body: &str, links: Vec<NoteLink>) -> NoteInput {
    NoteInput {
        title: title.into(),
        body: body.into(),
        links,
        ..Default::default()
    }
}

#[test]
fn note_links_company_and_project_and_keeps_body_as_text() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let p = project(&t, acme);
    let body = "Erster Termin <script>alert(1)</script> [Link](https://example.org)";
    let n = t
        .core
        .notes()
        .create(note(
            "Kick-off",
            body,
            vec![
                link(NoteEntity::Customer, acme),
                link(NoteEntity::Project, p),
            ],
        ))
        .unwrap();
    assert_eq!(n.title, "Kick-off");
    assert_eq!(n.body, body, "Text bleibt unverändert, kein HTML");
    assert_eq!(n.links.len(), 2);

    let by_company = t
        .core
        .notes()
        .list(NoteFilter {
            entity: Some(link(NoteEntity::Customer, acme)),
            query: None,
        })
        .unwrap();
    assert_eq!(by_company.iter().map(|n| n.id).collect::<Vec<_>>(), [n.id]);
    let by_project = t
        .core
        .notes()
        .list(NoteFilter {
            entity: Some(link(NoteEntity::Project, p)),
            query: None,
        })
        .unwrap();
    assert_eq!(by_project.len(), 1);
    assert_eq!(t.core.notes().get(n.id).unwrap(), n);
}

#[test]
fn loose_notes_are_allowed_and_listed() {
    let t = core();
    let n = t
        .core
        .notes()
        .create(note("Idee", "Ohne Verknüpfung", vec![]))
        .unwrap();
    let all = t.core.notes().list(NoteFilter::default()).unwrap();
    assert_eq!(all.iter().map(|n| n.id).collect::<Vec<_>>(), [n.id]);
}

#[test]
fn empty_note_is_rejected() {
    let t = core();
    let err = t.core.notes().create(note("  ", "\n", vec![])).unwrap_err();
    assert!(matches!(err, CoreError::Validation(_)), "{err:?}");
}

#[test]
fn links_must_exist_and_not_be_deleted() {
    let t = core();
    let err = t
        .core
        .notes()
        .create(note(
            "X",
            "",
            vec![link(NoteEntity::Customer, Uuid::now_v7())],
        ))
        .unwrap_err();
    assert!(matches!(err, CoreError::Validation(_)), "{err:?}");
    let err = t
        .core
        .notes()
        .create(note(
            "X",
            "",
            vec![link(NoteEntity::Project, Uuid::now_v7())],
        ))
        .unwrap_err();
    assert!(matches!(err, CoreError::Validation(_)), "{err:?}");

    let gone = company(&t, "Weg GmbH");
    t.core.customers().delete(gone).unwrap();
    let err = t
        .core
        .notes()
        .create(note("X", "", vec![link(NoteEntity::Customer, gone)]))
        .unwrap_err();
    assert!(matches!(err, CoreError::Validation(_)), "{err:?}");
}

#[test]
fn existing_link_to_since_deleted_customer_survives_update() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let n = t
        .core
        .notes()
        .create(note("A", "", vec![link(NoteEntity::Customer, acme)]))
        .unwrap();
    t.core.customers().delete(acme).unwrap();
    let updated = t
        .core
        .notes()
        .update(
            n.id,
            note("B", "neu", vec![link(NoteEntity::Customer, acme)]),
        )
        .unwrap();
    assert_eq!(updated.title, "B");
    assert_eq!(updated.links.len(), 1);
}

#[test]
fn update_replaces_links_and_keeps_noted_at_without_input() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let beta = company(&t, "Beta AG");
    let at = Utc.with_ymd_and_hms(2026, 11, 3, 9, 30, 0).unwrap();
    let n = t
        .core
        .notes()
        .create(NoteInput {
            noted_at: Some(at),
            ..note("A", "", vec![link(NoteEntity::Customer, acme)])
        })
        .unwrap();
    assert_eq!(n.noted_at, at);
    let u = t
        .core
        .notes()
        .update(n.id, note("A", "", vec![link(NoteEntity::Customer, beta)]))
        .unwrap();
    assert_eq!(u.noted_at, at);
    assert_eq!(u.links, vec![link(NoteEntity::Customer, beta)]);
}

#[test]
fn soft_delete_hides_note() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let n = t
        .core
        .notes()
        .create(note("A", "", vec![link(NoteEntity::Customer, acme)]))
        .unwrap();
    t.core.notes().delete(n.id).unwrap();
    assert!(
        t.core
            .notes()
            .list(NoteFilter::default())
            .unwrap()
            .is_empty()
    );
    assert!(matches!(
        t.core.notes().get(n.id).unwrap_err(),
        CoreError::NotFound
    ));
    assert!(matches!(
        t.core
            .notes()
            .update(n.id, note("B", "", vec![]))
            .unwrap_err(),
        CoreError::NotFound
    ));
}

#[test]
fn query_searches_title_and_body_case_folded() {
    let t = core();
    let a = t
        .core
        .notes()
        .create(note("Straßenfest", "", vec![]))
        .unwrap();
    let b = t
        .core
        .notes()
        .create(note("Telefonat", "Angebot für GROSSE Halle", vec![]))
        .unwrap();
    t.core
        .notes()
        .create(note("Sonstiges", "x", vec![]))
        .unwrap();
    let find = |q: &str| {
        let mut ids: Vec<Uuid> = t
            .core
            .notes()
            .list(NoteFilter {
                entity: None,
                query: Some(q.into()),
            })
            .unwrap()
            .into_iter()
            .map(|n| n.id)
            .collect();
        ids.sort();
        ids
    };
    assert_eq!(find("STRASSE"), [a.id]);
    assert_eq!(find("große"), [b.id]);
}

#[test]
fn list_is_newest_first() {
    let t = core();
    let old = t
        .core
        .notes()
        .create(NoteInput {
            noted_at: Some(Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap()),
            ..note("alt", "", vec![])
        })
        .unwrap();
    let new = t
        .core
        .notes()
        .create(NoteInput {
            noted_at: Some(Utc.with_ymd_and_hms(2026, 6, 1, 0, 0, 0).unwrap()),
            ..note("neu", "", vec![])
        })
        .unwrap();
    let ids: Vec<_> = t
        .core
        .notes()
        .list(NoteFilter::default())
        .unwrap()
        .into_iter()
        .map(|n| n.id)
        .collect();
    assert_eq!(ids, [new.id, old.id]);
}

#[test]
fn notes_carry_custom_fields_without_placeholders() {
    let t = core();
    let field = t
        .core
        .custom_fields()
        .create_field(
            CustomModel::Note,
            FieldInput {
                label: "Kanal".into(),
                key: None,
                field_type: FieldType::Text,
                required: false,
                options: vec![],
                link_model: None,
                show_on_documents: false,
                applies_to: None,
            },
        )
        .unwrap();
    assert_eq!(field.model, CustomModel::Note);
    assert_eq!(CustomModel::Note.label(), "Notiz");
    assert!(CustomModel::Note.placeholder_prefixes().is_empty());
    let mut custom = CustomValues::new();
    custom.insert(field.id.to_string(), CustomValue::Text("Telefon".into()));
    let n = t
        .core
        .notes()
        .create(NoteInput {
            custom: Some(custom.clone()),
            ..note("A", "", vec![])
        })
        .unwrap();
    assert_eq!(n.custom, custom);
    assert_eq!(
        t.core
            .custom_fields()
            .values(CustomModel::Note, n.id)
            .unwrap(),
        custom
    );
}

#[test]
fn deleting_project_drops_its_note_links() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let p = project(&t, acme);
    let n = t
        .core
        .notes()
        .create(note("A", "", vec![link(NoteEntity::Project, p)]))
        .unwrap();
    t.core.projects().delete(p).unwrap();
    assert!(t.core.notes().get(n.id).unwrap().links.is_empty());
}
