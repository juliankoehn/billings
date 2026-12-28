mod common;

use billings_core::contact::LinkChoice;
use billings_core::contact::memory::MemoryContacts;
use billings_core::custom_text::document_values;
use billings_core::error::CoreError;
use billings_core::model::custom::CustomModel;
use billings_core::model::customer::{CompanyLinkInput, Customer, CustomerInput, CustomerKind};
use billings_core::model::project::{ProjectContactInput, ProjectInput};
use common::*;
use rust_decimal_macros::dec;
use uuid::Uuid;

struct Setup {
    t: TestCore,
    acme: Uuid,
    beta: Uuid,
    nina: Uuid,
}

/// Nina ist Geschäftsführerin bei ACME (Hauptfirma) und Beirätin bei Beta.
fn setup() -> Setup {
    let t = issuable_core();
    let c = t.core.customers();
    let acme = c.create(customer_input("ACME")).unwrap().id;
    let beta = c.create(customer_input("Beta")).unwrap().id;
    let nina = c
        .create(CustomerInput {
            kind: CustomerKind::Person,
            first_name: "Nina".into(),
            last_name: "Nord".into(),
            company_id: Some(acme),
            position: "Geschäftsführerin".into(),
            email: "nina@acme.example".into(),
            phone: "040 1".into(),
            ..Default::default()
        })
        .unwrap()
        .id;
    c.add_company(nina, beta).unwrap();
    c.update_company_link(nina, beta, details("Beirätin", "nina@beta.example", ""))
        .unwrap();
    Setup {
        t,
        acme,
        beta,
        nina,
    }
}

fn details(position: &str, email: &str, phone: &str) -> CompanyLinkInput {
    CompanyLinkInput {
        position: position.into(),
        email: email.into(),
        phone: phone.into(),
    }
}

fn names(list: &[Customer]) -> Vec<String> {
    list.iter().map(Customer::display_name).collect()
}

fn others(c: &Customer) -> Vec<Uuid> {
    c.other_companies.iter().map(|l| l.company_id).collect()
}

fn invoice(s: &Setup, company: Uuid) -> Result<Uuid, CoreError> {
    let inv = draft_with(
        &s.t,
        company,
        None,
        vec![line("Arbeit", dec!(1), dec!(100), dec!(19))],
    );
    let mut input = draft_input(&inv, vec![line("Arbeit", dec!(1), dec!(100), dec!(19))]);
    input.attention_id = Some(s.nina);
    s.t.core.invoices().update_draft(inv.id, input)?;
    Ok(inv.id)
}

fn project(s: &Setup, company: Uuid) -> Uuid {
    s.t.core
        .projects()
        .create(ProjectInput {
            customer_id: company,
            name: "Relaunch".into(),
            contacts: Some(vec![ProjectContactInput {
                person_id: s.nina,
                role: String::new(),
            }]),
            ..Default::default()
        })
        .unwrap()
        .id
}

#[test]
fn contact_is_listed_at_every_company_with_its_details_there() {
    let s = setup();
    let c = s.t.core.customers();
    let at = |company| c.contacts_of(company).unwrap().remove(0);
    let acme = at(s.acme);
    assert_eq!(
        (acme.position.as_str(), acme.email.as_str()),
        ("Geschäftsführerin", "nina@acme.example")
    );
    let beta = at(s.beta);
    assert_eq!(names(std::slice::from_ref(&beta)), vec!["Nina Nord"]);
    // Leeres Telefon: Es gilt der Wert vom Kontakt.
    assert_eq!(
        (
            beta.position.as_str(),
            beta.email.as_str(),
            beta.phone.as_str()
        ),
        ("Beirätin", "nina@beta.example", "040 1")
    );
    // Der Datensatz selbst bleibt der der Hauptfirma.
    let nina = c.get(s.nina).unwrap();
    assert_eq!(nina.company_id, Some(s.acme));
    assert_eq!(nina.position, "Geschäftsführerin");
    assert_eq!(others(&nina), vec![s.beta]);
}

#[test]
fn first_company_becomes_the_main_one_and_adding_twice_is_harmless() {
    let s = setup();
    let c = s.t.core.customers();
    let p = c
        .create(CustomerInput {
            kind: CustomerKind::Person,
            last_name: "Privat".into(),
            ..Default::default()
        })
        .unwrap();
    let p = c.add_company(p.id, s.acme).unwrap();
    assert_eq!((p.company_id, others(&p)), (Some(s.acme), vec![]));
    c.add_company(p.id, s.acme).unwrap();
    c.add_company(p.id, s.beta).unwrap();
    let p = c.add_company(p.id, s.beta).unwrap();
    assert_eq!((p.company_id, others(&p)), (Some(s.acme), vec![s.beta]));
}

#[test]
fn only_people_join_and_only_live_companies_are_joined() {
    let s = setup();
    let c = s.t.core.customers();
    assert!(c.add_company(s.acme, s.beta).is_err());
    assert!(c.add_company(s.nina, s.nina).is_err());
    assert!(c.add_company(s.nina, Uuid::now_v7()).is_err());
    // Angaben gibt es nur zu einer bestehenden weiteren Firma.
    assert!(
        c.update_company_link(s.nina, s.acme, details("x", "", ""))
            .is_err()
    );
}

#[test]
fn invoice_to_other_company_uses_position_and_email_there() {
    let s = setup();
    let id = invoice(&s, s.beta).unwrap();
    let inv = s.t.core.invoices().issue(id, d(2026, 12, 28)).unwrap();
    let buyer = inv.snapshot.unwrap().buyer;
    assert_eq!(buyer.contact_name, "Nina Nord");
    assert_eq!(buyer.email, "nina@beta.example");

    let id = invoice(&s, s.acme).unwrap();
    let inv = s.t.core.invoices().issue(id, d(2026, 12, 28)).unwrap();
    assert_eq!(inv.snapshot.unwrap().buyer.email, "nina@acme.example");
}

#[test]
fn placeholders_follow_the_recipient_company() {
    let s = setup();
    let conn = rusqlite::Connection::open(s.t.core.data_dir().join("billings.sqlite3")).unwrap();
    let get = |company, key: &str| {
        document_values(
            &conn,
            &[(CustomModel::Customer, Some(company))],
            Some(s.nina),
            "EUR",
        )
        .unwrap()
        .0
        .remove(key)
        .flatten()
    };
    let position = "ansprechpartner.position";
    assert_eq!(get(s.acme, position).as_deref(), Some("Geschäftsführerin"));
    assert_eq!(get(s.beta, position).as_deref(), Some("Beirätin"));
    assert_eq!(
        get(s.beta, "ansprechpartner.telefon").as_deref(),
        Some("040 1")
    );
}

#[test]
fn removing_a_company_only_clears_documents_and_projects_there() {
    let s = setup();
    let (at_acme, at_beta) = (invoice(&s, s.acme).unwrap(), invoice(&s, s.beta).unwrap());
    let (p_acme, p_beta) = (project(&s, s.acme), project(&s, s.beta));
    let c = s.t.core.customers();
    let nina = c.remove_company(s.nina, s.beta).unwrap();
    assert_eq!((nina.company_id, others(&nina)), (Some(s.acme), vec![]));
    let attention = |id| s.t.core.invoices().get(id).unwrap().attention_id;
    assert_eq!(attention(at_acme), Some(s.nina));
    assert_eq!(attention(at_beta), None);
    let contacts = |id| s.t.core.projects().get(id).unwrap().contacts.len();
    assert_eq!((contacts(p_acme), contacts(p_beta)), (1, 0));
    assert!(invoice(&s, s.beta).is_err());
}

#[test]
fn removing_the_main_company_promotes_the_next_with_its_details() {
    let s = setup();
    let (at_acme, at_beta) = (invoice(&s, s.acme).unwrap(), invoice(&s, s.beta).unwrap());
    let c = s.t.core.customers();
    let nina = c.remove_company(s.nina, s.acme).unwrap();
    assert_eq!((nina.company_id, others(&nina)), (Some(s.beta), vec![]));
    assert_eq!(
        (
            nina.position.as_str(),
            nina.email.as_str(),
            nina.phone.as_str()
        ),
        ("Beirätin", "nina@beta.example", "040 1")
    );
    let attention = |id| s.t.core.invoices().get(id).unwrap().attention_id;
    assert_eq!(attention(at_acme), None);
    assert_eq!(attention(at_beta), Some(s.nina));
    // Die letzte Firma entfernen macht sie zum Privatkontakt mit Kundennummer.
    let nina = c.remove_company(s.nina, s.beta).unwrap();
    assert_eq!(nina.company_id, None);
    assert!(!nina.customer_number.is_empty());
}

#[test]
fn saving_the_dialog_keeps_other_companies_and_can_switch_the_main_one() {
    let s = setup();
    let c = s.t.core.customers();
    let mut input = CustomerInput::from(&c.get(s.nina).unwrap());
    input.note = "neu".into();
    let nina = c.update(s.nina, input.clone()).unwrap();
    assert_eq!(others(&nina), vec![s.beta]);
    // Weitere Firma als Firma gewählt: Sie wird Hauptfirma, ACME wird wie bisher verlassen.
    input.company_id = Some(s.beta);
    let nina = c.update(s.nina, input).unwrap();
    assert_eq!((nina.company_id, others(&nina)), (Some(s.beta), vec![]));
    assert_eq!(nina.position, "Beirätin");
}

#[test]
fn clearing_the_company_promotes_the_next_but_keeps_typed_values() {
    let s = setup();
    let c = s.t.core.customers();
    let mut input = CustomerInput::from(&c.get(s.nina).unwrap());
    input.company_id = None;
    input.position = "Vorständin".into();
    let nina = c.update(s.nina, input).unwrap();
    assert_eq!(nina.company_id, Some(s.beta));
    assert_eq!(nina.position, "Vorständin");
    assert_eq!(nina.email, "nina@beta.example");
}

#[test]
fn deleting_a_company_promotes_or_unlinks() {
    let s = setup();
    let c = s.t.core.customers();
    c.delete(s.acme).unwrap();
    let nina = c.get(s.nina).unwrap();
    assert_eq!((nina.company_id, others(&nina)), (Some(s.beta), vec![]));
    assert_eq!(nina.position, "Beirätin");
    assert_eq!(nina.customer_number, "");

    let s = setup();
    let c = s.t.core.customers();
    c.delete(s.beta).unwrap();
    let nina = c.get(s.nina).unwrap();
    assert_eq!((nina.company_id, others(&nina)), (Some(s.acme), vec![]));
}

#[test]
fn company_with_only_secondary_contacts_cannot_become_a_person() {
    let s = setup();
    let c = s.t.core.customers();
    let mut input = CustomerInput::from(&c.get(s.beta).unwrap());
    input.kind = CustomerKind::Person;
    input.last_name = "Beta".into();
    assert!(c.update(s.beta, input).is_err());
}

#[test]
fn turning_a_contact_into_a_company_drops_its_companies() {
    let s = setup();
    let c = s.t.core.customers();
    let mut input = CustomerInput::from(&c.get(s.nina).unwrap());
    input.kind = CustomerKind::Company;
    input.company_id = None;
    input.status_id = None;
    input.company_name = "Nord Beratung".into();
    let firm = c.update(s.nina, input).unwrap();
    assert_eq!(firm.kind, CustomerKind::Company);
    assert!(firm.other_companies.is_empty());
    assert!(c.contacts_of(s.beta).unwrap().is_empty());
}

#[test]
fn address_book_keeps_email_when_the_next_company_moves_up() {
    let t = core();
    let c = t.core.customers();
    let beta = c.create(customer_input("Beta")).unwrap().id;
    let mut card = contact_sample("c-1", "ACME", "Kiel");
    card.is_company = false;
    card.given_name = "Nina".into();
    card.family_name = "Nord".into();
    let src = MemoryContacts::new("memory", vec![card]);
    let nina = t
        .core
        .contacts()
        .create_customer(&src, "c-1", LinkChoice::default(), Default::default())
        .unwrap();
    assert_eq!(nina.kind, CustomerKind::Person);
    let acme = c.create(customer_input("Weitere GmbH")).unwrap().id;
    let nina = c.add_company(nina.id, acme).unwrap();
    let nina = c.add_company(nina.id, beta).unwrap();
    c.update_company_link(nina.id, beta, details("Beirätin", "nina@beta.example", ""))
        .unwrap();
    let mut now = c.get(nina.id).unwrap();
    while now.company_id != Some(beta) {
        now = c.remove_company(nina.id, now.company_id.unwrap()).unwrap();
    }
    assert_eq!(now.position, "Beirätin");
    assert_eq!(now.email, nina.email);
    // Die eigene E-Mail bei Beta gilt weiter, auch als Hauptfirma, und bleibt bearbeitbar.
    let at_beta = |c: &billings_core::services::customer::CustomerService| {
        c.contacts_of(beta).unwrap().remove(0).email
    };
    assert_eq!(at_beta(&c), "nina@beta.example");
    assert!(now.other_companies.is_empty());
    c.update_company_link(nina.id, beta, details("", "neu@beta.example", ""))
        .unwrap();
    assert_eq!(at_beta(&c), "neu@beta.example");
    c.update_company_link(nina.id, beta, details("", "", ""))
        .unwrap();
    assert_eq!(at_beta(&c), nina.email);
}

#[test]
fn changes_are_recorded() {
    let s = setup();
    let c = s.t.core.customers();
    c.remove_company(s.nina, s.beta).unwrap();
    let log: Vec<_> = c
        .changes(s.nina)
        .unwrap()
        .into_iter()
        .filter(|x| x.field == "otherCompanies")
        .map(|x| (x.old_value, x.new_value))
        .collect();
    assert_eq!(
        log[0],
        ("Beta (Beirätin, nina@beta.example)".into(), String::new())
    );
    assert_eq!(log.len(), 3);
}

/// Nina zusätzlich bei Gamma, ohne eigene Angaben dort.
fn with_gamma(s: &Setup) -> Uuid {
    let c = s.t.core.customers();
    let gamma = c.create(customer_input("Gamma")).unwrap().id;
    c.add_company(s.nina, gamma).unwrap();
    gamma
}

#[test]
fn promotion_does_not_change_the_email_at_third_companies() {
    for delete in [false, true] {
        let s = setup();
        let gamma = with_gamma(&s);
        let c = s.t.core.customers();
        if delete {
            c.delete(s.acme).unwrap();
        } else {
            c.remove_company(s.nina, s.acme).unwrap();
        }
        assert_eq!(c.get(s.nina).unwrap().email, "nina@beta.example");
        assert_eq!(
            c.contacts_of(gamma).unwrap()[0].email,
            "nina@acme.example",
            "delete: {delete}"
        );
    }
    // Ebenso beim Wechsel der Hauptfirma im Dialog.
    let s = setup();
    let gamma = with_gamma(&s);
    let c = s.t.core.customers();
    let mut input = CustomerInput::from(&c.get(s.nina).unwrap());
    input.company_id = Some(s.beta);
    c.update(s.nina, input).unwrap();
    assert_eq!(c.contacts_of(gamma).unwrap()[0].email, "nina@acme.example");
}

#[test]
fn deleting_a_company_clears_its_contacts_from_open_documents() {
    let s = setup();
    let (at_acme, at_beta) = (invoice(&s, s.acme).unwrap(), invoice(&s, s.beta).unwrap());
    let attention = |id| s.t.core.invoices().get(id).unwrap().attention_id;
    s.t.core.customers().delete(s.beta).unwrap();
    assert_eq!(
        (attention(at_acme), attention(at_beta)),
        (Some(s.nina), None)
    );
    s.t.core.customers().delete(s.acme).unwrap();
    assert_eq!(attention(at_acme), None);
}

#[test]
fn address_book_import_finds_a_contact_by_a_further_company() {
    let s = setup();
    let mut card = contact_sample("c-1", "Beta", "Kiel");
    card.is_company = false;
    card.given_name = "Nina".into();
    card.family_name = "Nord".into();
    card.emails.clear();
    let find = |card: &billings_core::contact::Contact| {
        let choice = LinkChoice::default();
        s.t.core.contacts().matches(card, choice).unwrap()
    };
    assert_eq!(find(&card)[0].customer_id, s.nina);
    card.given_name = "N.".into();
    card.emails = vec![billings_core::contact::LabeledEmail {
        label: "work".into(),
        address: "nina@beta.example".into(),
    }];
    assert_eq!(find(&card)[0].customer_id, s.nina);
}

#[test]
fn activities_appear_at_every_company() {
    use billings_core::model::activity::{ActivityEntity, ActivityInput, ActivityLink};
    let s = setup();
    let id =
        s.t.core
            .activities()
            .create(ActivityInput {
                type_id: Some(s.t.core.activity_types().list().unwrap()[0].id),
                subject: "Rückruf".into(),
                due_date: Some(d(2026, 1, 1)),
                done: true,
                links: vec![ActivityLink {
                    entity: ActivityEntity::Customer,
                    entity_id: s.nina,
                }],
                ..Default::default()
            })
            .unwrap()
            .id;
    for company in [s.acme, s.beta] {
        let page = s.t.core.timeline().for_customer(company, true, None, None);
        let json = serde_json::to_string(&page.unwrap()).unwrap();
        assert!(json.contains(&id.to_string()));
    }
}

#[test]
fn earlier_private_invoices_count_only_at_the_main_company() {
    let s = setup();
    let c = s.t.core.customers();
    let p = c
        .create(CustomerInput {
            last_name: "Privat".into(),
            kind: CustomerKind::Person,
            ..customer_input("")
        })
        .unwrap()
        .id;
    let lines = vec![line("Arbeit", dec!(1), dec!(100), dec!(19))];
    let inv = draft_with(&s.t, p, None, lines);
    s.t.core.invoices().issue(inv.id, d(2026, 12, 28)).unwrap();
    c.add_company(p, s.acme).unwrap();
    c.add_company(p, s.beta).unwrap();
    let revenue = |id| c.summary(id, d(2026, 12, 28)).unwrap().revenue_year;
    assert_eq!((revenue(s.acme), revenue(s.beta)), (dec!(100), dec!(0)));
}

/// Nach der Annahme gelöst: Position und Kontaktdaten der übrigen Firma gehören nicht auf ein
/// Dokument an Beta.
#[test]
fn placeholders_do_not_show_another_companys_details_after_leaving() {
    let s = setup();
    s.t.core.customers().remove_company(s.nina, s.beta).unwrap();
    let conn = rusqlite::Connection::open(s.t.core.data_dir().join("billings.sqlite3")).unwrap();
    let values = |company| {
        document_values(
            &conn,
            &[(CustomModel::Customer, Some(company))],
            Some(s.nina),
            "EUR",
        )
        .unwrap()
        .0
    };
    let at_beta = values(s.beta);
    assert_eq!(
        at_beta["ansprechpartner.name"].as_deref(),
        Some("Nina Nord")
    );
    for key in ["position", "email", "telefon"] {
        let key = format!("ansprechpartner.{key}");
        assert_eq!(at_beta[&key], None, "{key}");
        assert!(values(s.acme)[&key].is_some(), "{key}");
    }
}
