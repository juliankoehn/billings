use billings_core::contact::contract::assert_contact_source_contract;
use billings_core::contact::*;

const GUIDE: &str = include_str!("../../../docs/contacts.md");

/// Der Adapter aus `docs/contacts.md`, Abschnitt „Ein Adapter in 40 Zeilen“.
struct SingleContact(Contact);

impl ContactSource for SingleContact {
    fn id(&self) -> &'static str {
        "single"
    }
    fn name(&self) -> String {
        "Einzelner Kontakt".into()
    }
    fn availability(&self) -> Availability {
        Availability::Available
    }
    fn request_access(&self) -> Result<Availability, ContactError> {
        Ok(Availability::Available)
    }
    fn search(&self, query: &str, limit: usize) -> Result<Vec<ContactSummary>, ContactError> {
        let hay = format!("{} {}", self.0.organization, self.0.family_name).to_lowercase();
        if limit == 0 || !hay.contains(&query.trim().to_lowercase()) {
            return Ok(vec![]);
        }
        Ok(vec![ContactSummary {
            reference: self.0.reference.clone(),
            label: self.0.organization.clone(),
            subtitle: String::new(),
        }])
    }
    fn get(&self, external_id: &str) -> Result<Option<Contact>, ContactError> {
        Ok((external_id == self.0.reference.external_id).then(|| self.0.clone()))
    }
    fn open_in_app(&self, _external_id: &str) -> Result<(), ContactError> {
        Ok(())
    }
}

#[test]
fn docs_example_adapter_compiles_and_passes_contract() {
    let known = Contact {
        reference: ContactRef {
            source: "single".into(),
            external_id: "1".into(),
        },
        given_name: "Erika".into(),
        family_name: "Beispiel".into(),
        organization: "Beispiel GmbH".into(),
        addresses: vec![],
        emails: vec![],
        phones: vec![],
        is_company: false,
    };
    assert_contact_source_contract(&SingleContact(known.clone()), &known);
}

#[test]
fn guide_names_the_entry_points() {
    for word in [
        "ContactSource",
        "assert_contact_source_contract",
        "machine_id",
        "default_sources",
        "SingleContact",
    ] {
        assert!(
            GUIDE.contains(word),
            "docs/contacts.md erwähnt {word} nicht"
        );
    }
}
