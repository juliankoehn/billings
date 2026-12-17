//! macOS-Adapter: Contacts.framework über `objc2-contacts`.
//! Die Abbildung `map_contact` ist reine Logik und ohne Berechtigung testbar.

use billings_core::contact::{
    Availability, Contact, ContactError, ContactRef, ContactSource, ContactSummary, LabeledEmail,
    LabeledPhone, PostalAddress,
};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{Bool, ProtocolObject};
use objc2::{AnyThread, Message};
use objc2_contacts::{
    CNAuthorizationStatus, CNContact, CNContactEmailAddressesKey, CNContactFamilyNameKey,
    CNContactFetchRequest, CNContactGivenNameKey, CNContactIdentifierKey,
    CNContactOrganizationNameKey, CNContactPhoneNumbersKey, CNContactPostalAddressesKey,
    CNContactStore, CNContactType, CNContactTypeKey, CNEntityType, CNKeyDescriptor,
};
use objc2_foundation::{NSArray, NSBundle, NSError, NSString};
use std::ptr::NonNull;
use std::sync::mpsc;
use std::time::Duration;

pub const SOURCE_ID: &str = "mac-contacts";
const CN_RECORD_DOES_NOT_EXIST: isize = 200;

pub struct RawAddress {
    pub street: String,
    pub postal_code: String,
    pub city: String,
    pub iso_country: String,
    pub country: String,
}

pub struct RawContact {
    pub identifier: String,
    pub given_name: String,
    pub family_name: String,
    pub organization: String,
    pub addresses: Vec<(Option<String>, RawAddress)>,
    pub emails: Vec<(Option<String>, String)>,
    pub phones: Vec<(Option<String>, String)>,
    /// `CNContactType.organization`: „Als Firma anzeigen“.
    pub is_organization: bool,
}

/// `_$!<Work>!$_` -> `work`; freie Bezeichnungen bleiben (kleingeschrieben) erhalten.
pub fn normalize_label(raw: Option<&str>) -> String {
    let raw = raw.unwrap_or("").trim();
    let inner = raw
        .strip_prefix("_$!<")
        .and_then(|s| s.strip_suffix(">!$_"))
        .unwrap_or(raw);
    inner.to_lowercase()
}

pub fn map_contact(raw: RawContact) -> Contact {
    Contact {
        reference: ContactRef {
            source: SOURCE_ID.into(),
            external_id: raw.identifier,
        },
        given_name: raw.given_name,
        family_name: raw.family_name,
        organization: raw.organization,
        addresses: raw
            .addresses
            .into_iter()
            .map(|(label, a)| PostalAddress {
                label: normalize_label(label.as_deref()),
                street: a.street,
                postal_code: a.postal_code,
                city: a.city,
                country: if a.iso_country.trim().is_empty() {
                    a.country
                } else {
                    a.iso_country.to_uppercase()
                },
            })
            .collect(),
        emails: raw
            .emails
            .into_iter()
            .map(|(label, address)| LabeledEmail {
                label: normalize_label(label.as_deref()),
                address,
            })
            .collect(),
        phones: raw
            .phones
            .into_iter()
            .map(|(label, number)| LabeledPhone {
                label: normalize_label(label.as_deref()),
                number,
            })
            .collect(),
        is_company: raw.is_organization,
    }
}

pub struct MacContacts;

fn other(e: Retained<NSError>) -> ContactError {
    ContactError::Other(e.localizedDescription().to_string())
}

fn usage_description_present() -> bool {
    let key = NSString::from_str("NSContactsUsageDescription");
    NSBundle::mainBundle()
        .objectForInfoDictionaryKey(&key)
        .is_some()
}

fn keys() -> Retained<NSArray<ProtocolObject<dyn CNKeyDescriptor>>> {
    // SAFETY: die Schlüssel sind statische NSString-Konstanten des Frameworks.
    let all: [&NSString; 8] = unsafe {
        [
            CNContactIdentifierKey,
            CNContactGivenNameKey,
            CNContactFamilyNameKey,
            CNContactOrganizationNameKey,
            CNContactPostalAddressesKey,
            CNContactEmailAddressesKey,
            CNContactPhoneNumbersKey,
            CNContactTypeKey,
        ]
    };
    let objs: Vec<_> = all
        .iter()
        .map(|k| ProtocolObject::from_retained((*k).retain()))
        .collect();
    NSArray::from_retained_slice(&objs)
}

fn raw_from(c: &CNContact) -> RawContact {
    // SAFETY: nur Lesezugriffe auf geladene Schlüssel.
    unsafe {
        RawContact {
            identifier: c.identifier().to_string(),
            given_name: c.givenName().to_string(),
            family_name: c.familyName().to_string(),
            organization: c.organizationName().to_string(),
            addresses: c
                .postalAddresses()
                .iter()
                .map(|lv| {
                    let a = lv.value();
                    (
                        lv.label().map(|l| l.to_string()),
                        RawAddress {
                            street: a.street().to_string(),
                            postal_code: a.postalCode().to_string(),
                            city: a.city().to_string(),
                            iso_country: a.ISOCountryCode().to_string(),
                            country: a.country().to_string(),
                        },
                    )
                })
                .collect(),
            emails: c
                .emailAddresses()
                .iter()
                .map(|lv| (lv.label().map(|l| l.to_string()), lv.value().to_string()))
                .collect(),
            phones: c
                .phoneNumbers()
                .iter()
                .map(|lv| {
                    (
                        lv.label().map(|l| l.to_string()),
                        lv.value().stringValue().to_string(),
                    )
                })
                .collect(),
            is_organization: c.contactType() == CNContactType::Organization,
        }
    }
}

fn label_of(c: &Contact) -> String {
    if c.organization.trim().is_empty() {
        format!("{} {}", c.given_name, c.family_name)
            .trim()
            .to_string()
    } else {
        c.organization.clone()
    }
}

impl ContactSource for MacContacts {
    fn id(&self) -> &'static str {
        SOURCE_ID
    }

    fn name(&self) -> String {
        "Kontakte (macOS)".into()
    }

    fn availability(&self) -> Availability {
        if !usage_description_present() {
            // Ohne Info.plist-Text (z. B. `tauri dev`) bricht macOS beim Zugriff das Programm ab.
            return Availability::Unsupported;
        }
        // SAFETY: Klassenmethode ohne Seiteneffekte.
        let status =
            unsafe { CNContactStore::authorizationStatusForEntityType(CNEntityType::Contacts) };
        match status {
            CNAuthorizationStatus::Authorized | CNAuthorizationStatus::Limited => {
                Availability::Available
            }
            CNAuthorizationStatus::NotDetermined => Availability::NeedsPermission,
            _ => Availability::Denied,
        }
    }

    fn request_access(&self) -> Result<Availability, ContactError> {
        if self.availability() != Availability::NeedsPermission {
            return Ok(self.availability());
        }
        let (tx, rx) = mpsc::channel();
        let block = RcBlock::new(move |granted: Bool, _err: *mut NSError| {
            let _ = tx.send(granted.as_bool());
        });
        // SAFETY: Block lebt bis zum Ende des Aufrufs; Rückruf läuft auf beliebiger Queue.
        unsafe {
            CNContactStore::new()
                .requestAccessForEntityType_completionHandler(CNEntityType::Contacts, &block);
        }
        match rx.recv_timeout(Duration::from_secs(120)) {
            Ok(true) => Ok(Availability::Available),
            Ok(false) => Ok(Availability::Denied),
            Err(_) => Err(ContactError::Other(
                "Zeitüberschreitung bei der Berechtigungsabfrage".into(),
            )),
        }
    }

    fn search(&self, query: &str, limit: usize) -> Result<Vec<ContactSummary>, ContactError> {
        if self.availability() != Availability::Available {
            return Err(ContactError::PermissionDenied);
        }
        let q = query.trim().to_lowercase();
        let mut out: Vec<Contact> = Vec::new();
        let all: std::cell::RefCell<Vec<Contact>> = std::cell::RefCell::new(Vec::new());
        // SAFETY: Fetch-Request mit geladenen Schlüsseln; Block lebt während des Aufrufs.
        unsafe {
            let req =
                CNContactFetchRequest::initWithKeysToFetch(CNContactFetchRequest::alloc(), &keys());
            let store = CNContactStore::new();
            let mut err = None;
            let collect = RcBlock::new(|c: NonNull<CNContact>, _stop: NonNull<Bool>| {
                all.borrow_mut().push(map_contact(raw_from(c.as_ref())));
            });
            let ok = store.enumerateContactsWithFetchRequest_error_usingBlock(
                &req,
                Some(&mut err),
                &collect,
            );
            if !ok {
                return Err(err.map(other).unwrap_or(ContactError::Unavailable));
            }
        }
        for c in all.into_inner() {
            let hay =
                format!("{} {} {}", c.given_name, c.family_name, c.organization).to_lowercase();
            if q.is_empty() || hay.contains(&q) {
                out.push(c);
            }
            if out.len() >= limit {
                break;
            }
        }
        Ok(out
            .into_iter()
            .map(|c| ContactSummary {
                label: label_of(&c),
                subtitle: c
                    .addresses
                    .first()
                    .map(|a| a.city.clone())
                    .unwrap_or_default(),
                reference: c.reference,
            })
            .collect())
    }

    fn get(&self, external_id: &str) -> Result<Option<Contact>, ContactError> {
        if self.availability() != Availability::Available {
            return Err(ContactError::PermissionDenied);
        }
        let id = NSString::from_str(external_id);
        // SAFETY: Schlüssel wie in `keys()`.
        let result = unsafe {
            CNContactStore::new().unifiedContactWithIdentifier_keysToFetch_error(&id, &keys())
        };
        match result {
            Ok(c) => Ok(Some(map_contact(raw_from(&c)))),
            Err(e) if e.code() == CN_RECORD_DOES_NOT_EXIST => Ok(None),
            Err(e) => Err(other(e)),
        }
    }

    fn open_in_app(&self, external_id: &str) -> Result<(), ContactError> {
        std::process::Command::new("open")
            .arg(format!("addressbook://{external_id}"))
            .status()
            .map_err(|e| ContactError::Other(e.to_string()))
            .and_then(|s| {
                if s.success() {
                    Ok(())
                } else {
                    Err(ContactError::Other(
                        "Kontakte-App konnte nicht geöffnet werden".into(),
                    ))
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw() -> RawContact {
        RawContact {
            identifier: "ABC:ABPerson".into(),
            given_name: "Erika".into(),
            family_name: "Beispiel".into(),
            organization: "Beispiel GmbH".into(),
            addresses: vec![
                (
                    Some("_$!<Home>!$_".into()),
                    RawAddress {
                        street: "A 1".into(),
                        postal_code: "1".into(),
                        city: "X".into(),
                        iso_country: "de".into(),
                        country: "Deutschland".into(),
                    },
                ),
                (
                    Some("_$!<Work>!$_".into()),
                    RawAddress {
                        street: "B 2".into(),
                        postal_code: "2".into(),
                        city: "Y".into(),
                        iso_country: "".into(),
                        country: "Frankreich".into(),
                    },
                ),
            ],
            emails: vec![
                (Some("_$!<Work>!$_".into()), "a@b.de".into()),
                (None, "c@d.de".into()),
            ],
            phones: vec![
                (Some("_$!<Mobile>!$_".into()), "+49 170 1".into()),
                (Some("_$!<Work>!$_".into()), "+49 431 2".into()),
            ],
            is_organization: false,
        }
    }

    #[test]
    fn map_contact_prefers_work_labels_and_keeps_order() {
        let c = map_contact(raw());
        assert_eq!(c.addresses[0].label, "home");
        assert_eq!(c.addresses[1].label, "work");
        assert_eq!(c.default_choice().address_index, 1);
        assert_eq!(c.reference.external_id, "ABC:ABPerson");
    }

    #[test]
    fn map_country_uses_iso_code_else_text() {
        let c = map_contact(raw());
        assert_eq!(c.addresses[0].country, "DE");
        assert_eq!(c.addresses[1].country, "Frankreich");
    }

    #[test]
    fn map_contact_handles_missing_parts() {
        let c = map_contact(RawContact {
            identifier: "x".into(),
            given_name: String::new(),
            family_name: String::new(),
            organization: "Nur Firma".into(),
            addresses: vec![],
            emails: vec![],
            phones: vec![],
            is_organization: false,
        });
        assert!(c.addresses.is_empty() && c.emails.is_empty());
        let f = c.fields(&c.default_choice());
        assert_eq!(
            (f.company_name.as_str(), f.street.as_str(), f.email.as_str()),
            ("Nur Firma", "", "")
        );
    }

    #[test]
    fn map_contact_reads_phones_and_type() {
        let c = map_contact(raw());
        assert_eq!(c.phones[0].label, "mobile");
        assert_eq!(c.fields(&c.default_choice()).phone, "+49 431 2");
        assert!(!c.is_company);
        let org = map_contact(RawContact {
            is_organization: true,
            ..raw()
        });
        assert!(org.is_company);
        assert!(org.fields(&org.default_choice()).is_company);
    }

    #[test]
    fn map_label_strips_cnlabel_wrappers() {
        assert_eq!(normalize_label(Some("_$!<Work>!$_")), "work");
        assert_eq!(normalize_label(Some("Büro")), "büro");
        assert_eq!(normalize_label(None), "");
    }

    #[test]
    #[ignore = "braucht eine Mac-Umgebung; liest nur den Berechtigungsstatus"]
    fn real_store_smoke() {
        let _ = MacContacts.availability();
    }
}
