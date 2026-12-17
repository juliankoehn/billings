use billings_core::contact::contract::assert_contact_source_contract;
use billings_core::contact::memory::MemoryContacts;
use billings_core::contact::*;

fn addr(label: &str, street: &str) -> PostalAddress {
    PostalAddress {
        label: label.into(),
        street: street.into(),
        postal_code: "24103".into(),
        city: "Kiel".into(),
        country: "DE".into(),
    }
}

fn mail(label: &str, a: &str) -> LabeledEmail {
    LabeledEmail {
        label: label.into(),
        address: a.into(),
    }
}

pub fn sample() -> Contact {
    Contact {
        reference: ContactRef {
            source: "memory".into(),
            external_id: "c-1".into(),
        },
        given_name: "Erika".into(),
        family_name: "Beispiel".into(),
        organization: "Beispiel GmbH".into(),
        addresses: vec![addr("home", "Privatweg 1"), addr("work", "Werkstraße 2")],
        emails: vec![
            mail("home", "privat@example.org"),
            mail("work", "büro@example.org"),
        ],
        phones: vec![],
        is_company: false,
    }
}

#[test]
fn default_choice_prefers_work_address_and_email() {
    let c = sample();
    assert_eq!(
        c.default_choice(),
        LinkChoice {
            address_index: 1,
            email_index: 1,
            ..Default::default()
        }
    );
    let f = c.fields(&c.default_choice());
    assert_eq!(f.street, "Werkstraße 2");
    assert_eq!(f.email, "büro@example.org");
}

#[test]
fn fields_join_given_and_family_name() {
    let c = sample();
    let f = c.fields(&c.default_choice());
    assert_eq!(f.contact_name, "Erika Beispiel");
    assert_eq!(f.company_name, "Beispiel GmbH");
}

#[test]
fn choice_out_of_range_falls_back_to_default() {
    let c = sample();
    let f = c.fields(&LinkChoice {
        address_index: 9,
        email_index: 9,
        ..Default::default()
    });
    assert_eq!(f.street, "Werkstraße 2");
    assert_eq!(f.email, "büro@example.org");
}

#[test]
fn fields_are_trimmed_and_empty_contact_is_empty() {
    let mut c = sample();
    c.organization = "  Beispiel GmbH \n".into();
    assert_eq!(c.fields(&c.default_choice()).company_name, "Beispiel GmbH");
    c.addresses.clear();
    c.emails.clear();
    let f = c.fields(&c.default_choice());
    assert_eq!((f.street.as_str(), f.email.as_str()), ("", ""));
}

#[test]
fn memory_contacts_pass_the_contract() {
    let c = sample();
    assert_contact_source_contract(&MemoryContacts::new("memory", vec![c.clone()]), &c);
}

struct Liar;
impl ContactSource for Liar {
    fn id(&self) -> &'static str {
        "liar"
    }
    fn name(&self) -> String {
        "Liar".into()
    }
    fn availability(&self) -> Availability {
        Availability::Available
    }
    fn request_access(&self) -> Result<Availability, ContactError> {
        Ok(Availability::Available)
    }
    fn search(&self, _: &str, _: usize) -> Result<Vec<ContactSummary>, ContactError> {
        Ok(vec![])
    }
    fn get(&self, _: &str) -> Result<Option<Contact>, ContactError> {
        Ok(Some(sample()))
    }
    fn open_in_app(&self, _: &str) -> Result<(), ContactError> {
        Ok(())
    }
}

#[test]
#[should_panic]
fn contract_detects_a_source_that_invents_contacts() {
    assert_contact_source_contract(&Liar, &sample());
}
