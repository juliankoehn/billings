use super::*;
use std::sync::Mutex;

/// Referenzadapter im Speicher: für Tests und als Vorlage für weitere Adapter.
pub struct MemoryContacts {
    id: &'static str,
    contacts: Mutex<Vec<Contact>>,
}

impl MemoryContacts {
    pub fn new(id: &'static str, contacts: Vec<Contact>) -> Self {
        Self {
            id,
            contacts: Mutex::new(contacts),
        }
    }

    /// Fügt einen Kontakt hinzu oder ersetzt den mit gleicher Kennung.
    pub fn set(&self, contact: Contact) {
        let mut all = self.contacts.lock().unwrap();
        match all
            .iter_mut()
            .find(|c| c.reference.external_id == contact.reference.external_id)
        {
            Some(slot) => *slot = contact,
            None => all.push(contact),
        }
    }

    pub fn remove(&self, external_id: &str) {
        self.contacts
            .lock()
            .unwrap()
            .retain(|c| c.reference.external_id != external_id);
    }
}

impl ContactSource for MemoryContacts {
    fn id(&self) -> &'static str {
        self.id
    }
    fn name(&self) -> String {
        "Speicher".into()
    }
    fn availability(&self) -> Availability {
        Availability::Available
    }
    fn request_access(&self) -> Result<Availability, ContactError> {
        Ok(Availability::Available)
    }
    fn search(&self, query: &str, limit: usize) -> Result<Vec<ContactSummary>, ContactError> {
        let q = query.trim().to_lowercase();
        Ok(self
            .contacts
            .lock()
            .unwrap()
            .iter()
            .filter(|c| {
                q.is_empty()
                    || format!("{} {} {}", c.given_name, c.family_name, c.organization)
                        .to_lowercase()
                        .contains(&q)
            })
            .take(limit)
            .map(|c| ContactSummary {
                reference: c.reference.clone(),
                label: if c.organization.trim().is_empty() {
                    format!("{} {}", c.given_name, c.family_name)
                        .trim()
                        .to_string()
                } else {
                    c.organization.clone()
                },
                subtitle: c
                    .addresses
                    .first()
                    .map(|a| a.city.clone())
                    .unwrap_or_default(),
            })
            .collect())
    }
    fn get(&self, external_id: &str) -> Result<Option<Contact>, ContactError> {
        Ok(self
            .contacts
            .lock()
            .unwrap()
            .iter()
            .find(|c| c.reference.external_id == external_id)
            .cloned())
    }
    fn open_in_app(&self, _external_id: &str) -> Result<(), ContactError> {
        Ok(())
    }
}
