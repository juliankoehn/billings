mod common;

use billings_core::error::CoreError;
use billings_core::model::article::ArticleInput;
use billings_core::model::customer::{CustomerInput, CustomerKind};
use billings_core::model::project::{ProjectContactInput, ProjectInput, ProjectRateInput};
use billings_core::model::time::{BillGrouping, BillHoursInput, TimeEntryInput};
use common::*;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn company(t: &TestCore, name: &str) -> Uuid {
    t.core.customers().create(customer_input(name)).unwrap().id
}

fn person_input(last: &str, company: Option<Uuid>) -> CustomerInput {
    CustomerInput {
        kind: CustomerKind::Person,
        first_name: "Erika".into(),
        last_name: last.into(),
        company_id: company,
        street: "Gartenweg 3".into(),
        postal_code: "20095".into(),
        city: "Hamburg".into(),
        country: "DE".into(),
        ..Default::default()
    }
}

fn person(t: &TestCore, last: &str, company: Option<Uuid>) -> Uuid {
    t.core
        .customers()
        .create(person_input(last, company))
        .unwrap()
        .id
}

fn contact(id: Uuid, role: &str) -> ProjectContactInput {
    ProjectContactInput {
        person_id: id,
        role: role.into(),
    }
}

fn project_with(
    t: &TestCore,
    customer: Uuid,
    contacts: Vec<ProjectContactInput>,
) -> Result<billings_core::model::project::Project, CoreError> {
    t.core.projects().create(ProjectInput {
        customer_id: customer,
        name: "Relaunch".into(),
        contacts: Some(contacts),
        ..Default::default()
    })
}

fn input_of(p: &billings_core::model::project::Project) -> ProjectInput {
    ProjectInput {
        customer_id: p.customer_id,
        name: p.name.clone(),
        number: p.number.clone(),
        color: p.color.clone(),
        contacts: None,
        ..Default::default()
    }
}

#[test]
fn contacts_keep_order_and_role() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let a = person(&t, "A", Some(acme));
    let b = person(&t, "B", Some(acme));
    let p = project_with(
        &t,
        acme,
        vec![contact(b, " Technik "), contact(a, "Einkauf")],
    )
    .unwrap();
    let got: Vec<_> = p
        .contacts
        .iter()
        .map(|c| (c.person_id, c.role.as_str(), c.position))
        .collect();
    assert_eq!(got, [(b, "Technik", 0), (a, "Einkauf", 1)]);
    assert_eq!(t.core.projects().get(p.id).unwrap().contacts, p.contacts);
}

#[test]
fn only_persons_of_the_recipient_company() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let beta = company(&t, "Beta AG");
    let other = person(&t, "Fremd", Some(beta));
    let solo = person(&t, "Solo", None);
    for wrong in [other, solo, beta, Uuid::now_v7()] {
        let err = project_with(&t, acme, vec![contact(wrong, "")]).unwrap_err();
        assert!(matches!(err, CoreError::Validation(_)), "{err:?}");
    }
    let a = person(&t, "A", Some(acme));
    let err = project_with(&t, acme, vec![contact(a, ""), contact(a, "")]).unwrap_err();
    assert!(matches!(err, CoreError::Validation(_)), "doppelt: {err:?}");

    let gone = person(&t, "Weg", Some(acme));
    t.core.customers().delete(gone).unwrap();
    let err = project_with(&t, acme, vec![contact(gone, "")]).unwrap_err();
    assert!(matches!(err, CoreError::Validation(_)), "{err:?}");
}

#[test]
fn person_recipient_has_no_contacts() {
    let t = core();
    let solo = person(&t, "Solo", None);
    let acme = company(&t, "ACME GmbH");
    let a = person(&t, "A", Some(acme));
    let err = project_with(&t, solo, vec![contact(a, "")]).unwrap_err();
    assert!(matches!(err, CoreError::Validation(_)), "{err:?}");
    assert!(project_with(&t, solo, vec![]).unwrap().contacts.is_empty());
}

#[test]
fn update_with_none_keeps_contacts_and_some_replaces() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let a = person(&t, "A", Some(acme));
    let b = person(&t, "B", Some(acme));
    let p = project_with(&t, acme, vec![contact(a, "Einkauf")]).unwrap();
    let mut input = input_of(&p);
    input.name = "Neu".into();
    let u = t.core.projects().update(p.id, input.clone()).unwrap();
    assert_eq!(u.contacts, p.contacts);
    input.contacts = Some(vec![contact(b, "")]);
    let u = t.core.projects().update(p.id, input).unwrap();
    assert_eq!(
        u.contacts.iter().map(|c| c.person_id).collect::<Vec<_>>(),
        [b]
    );
}

#[test]
fn changing_recipient_drops_old_contacts() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let beta = company(&t, "Beta AG");
    let a = person(&t, "A", Some(acme));
    let p = project_with(&t, acme, vec![contact(a, "")]).unwrap();
    let mut input = input_of(&p);
    input.customer_id = beta;
    let u = t.core.projects().update(p.id, input).unwrap();
    assert!(u.contacts.is_empty());
}

#[test]
fn person_changing_company_leaves_projects_of_old_company() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let beta = company(&t, "Beta AG");
    let a = person(&t, "A", Some(acme));
    let b = person(&t, "B", Some(acme));
    let p = project_with(&t, acme, vec![contact(a, ""), contact(b, "")]).unwrap();
    t.core
        .customers()
        .update(a, person_input("A", Some(beta)))
        .unwrap();
    let after = t.core.projects().get(p.id).unwrap();
    assert_eq!(
        after
            .contacts
            .iter()
            .map(|c| c.person_id)
            .collect::<Vec<_>>(),
        [b]
    );
}

#[test]
fn deleted_person_leaves_projects() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let a = person(&t, "A", Some(acme));
    let p = project_with(&t, acme, vec![contact(a, "")]).unwrap();
    t.core.customers().delete(a).unwrap();
    assert!(t.core.projects().get(p.id).unwrap().contacts.is_empty());
}

fn billable_project(t: &TestCore, customer: Uuid, contacts: Vec<ProjectContactInput>) -> Uuid {
    let dev = t
        .core
        .articles()
        .create(ArticleInput {
            title: "Entwicklung".into(),
            description: String::new(),
            unit_code: "HUR".into(),
            unit_price: dec!(95),
            tax_rate: dec!(19),
            custom: None,
        })
        .unwrap()
        .id;
    t.core
        .projects()
        .create(ProjectInput {
            customer_id: customer,
            name: "Relaunch".into(),
            rates: vec![ProjectRateInput {
                article_id: dev,
                hourly_rate: None,
            }],
            contacts: Some(contacts),
            ..Default::default()
        })
        .unwrap()
        .id
}

fn bill(t: &TestCore, project: Uuid) -> billings_core::model::invoice::Invoice {
    let entry = t
        .core
        .time()
        .create(TimeEntryInput {
            project_id: project,
            date: d(2026, 11, 3),
            minutes: 60,
            note: "Arbeit".into(),
            article_id: None,
            billable: true,
            quantity: None,
        })
        .unwrap()
        .id;
    t.core
        .time()
        .bill(
            BillHoursInput {
                project_id: project,
                entry_ids: vec![entry],
                grouping: BillGrouping::Single,
                draft_id: None,
                title: None,
                unit_price: None,
                tax_rate: None,
                time_report: false,
                overrides: Vec::new(),
            },
            d(2026, 12, 2),
        )
        .unwrap()
}

#[test]
fn billed_time_gets_first_contact_as_attention() {
    let t = issuable_core();
    let acme = company(&t, "ACME GmbH");
    let a = person(&t, "A", Some(acme));
    let b = person(&t, "B", Some(acme));
    let p = billable_project(&t, acme, vec![contact(b, ""), contact(a, "")]);
    assert_eq!(bill(&t, p).attention_id, Some(b));

    let without = billable_project(&t, acme, vec![]);
    assert_eq!(bill(&t, without).attention_id, None);
}

#[test]
fn assigning_project_to_draft_sets_first_contact_when_none() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let a = person(&t, "A", Some(acme));
    let b = person(&t, "B", Some(acme));
    let p = project_with(&t, acme, vec![contact(a, "")]).unwrap();

    let inv = t
        .core
        .invoices()
        .create_draft(acme, d(2026, 12, 1))
        .unwrap();
    let inv = t.core.invoices().set_project(inv.id, Some(p.id)).unwrap();
    assert_eq!(inv.attention_id, Some(a));

    // Über den Entwurfsdialog: Projekt neu gewählt, kein Ansprechpartner.
    let inv2 = t
        .core
        .invoices()
        .create_draft(acme, d(2026, 12, 1))
        .unwrap();
    let mut input = draft_input(&inv2, vec![]);
    input.project_id = Some(p.id);
    let inv2 = t.core.invoices().update_draft(inv2.id, input).unwrap();
    assert_eq!(inv2.attention_id, Some(a));

    // Ein gewählter Ansprechpartner bleibt.
    let inv3 = t
        .core
        .invoices()
        .create_draft(acme, d(2026, 12, 1))
        .unwrap();
    let mut input = draft_input(&inv3, vec![]);
    input.project_id = Some(p.id);
    input.attention_id = Some(b);
    let inv3 = t.core.invoices().update_draft(inv3.id, input).unwrap();
    assert_eq!(inv3.attention_id, Some(b));
}
