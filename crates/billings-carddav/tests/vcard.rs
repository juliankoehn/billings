use billings_carddav::map_vcard;
use billings_core::contact::Contact;

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("tests/fixtures/{name}.vcf")).unwrap()
}

fn card(adr: &str) -> Contact {
    let raw = format!(
        "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Test Person\r\nN:Person;Test;;;\r\nUID:T-1\r\n{adr}\r\nEND:VCARD\r\n"
    );
    map_vcard("carddav", &raw, "fallback.vcf").expect("contact")
}

#[test]
fn icloud_v3_full() {
    let c = map_vcard("carddav", &fixture("icloud_v3_full"), "x.vcf").unwrap();
    assert_eq!(c.reference.source, "carddav");
    assert_eq!(c.reference.external_id, "ABC-123");
    assert_eq!(c.given_name, "Max");
    assert_eq!(c.family_name, "Mustermann");
    assert_eq!(c.organization, "Max GmbH");
    assert_eq!(c.addresses.len(), 1);
    let a = &c.addresses[0];
    assert_eq!(a.label, "work");
    assert_eq!(a.street, "Hauptstr. 1, Haus B");
    assert_eq!(a.postal_code, "50667");
    assert_eq!(a.city, "Köln");
    assert_eq!(a.country, "DE");
    let labels: Vec<_> = c
        .emails
        .iter()
        .map(|e| (e.label.as_str(), e.address.as_str()))
        .collect();
    assert_eq!(labels[0], ("work", "info@max.example"));
    assert_eq!(labels[1], ("home", "privat@example.org"));
}

#[test]
fn maps_country_names() {
    for (raw, want) in [
        ("Germany", "DE"),
        ("Deutschland", "DE"),
        ("DE", "DE"),
        ("Österreich", "AT"),
        ("Schweiz", "CH"),
        ("Atlantis", "Atlantis"),
    ] {
        let c = card(&format!("ADR;TYPE=WORK:;;Weg 1;Ort;;12345;{raw}"));
        assert_eq!(c.addresses[0].country, want, "{raw}");
    }
}

#[test]
fn missing_country_stays_empty() {
    let c = card("ADR;TYPE=WORK:;;Weg 1;Ort;;12345;");
    assert_eq!(c.addresses[0].country, "");
}

#[test]
fn po_box_and_extended_prefix_street() {
    let c = card("ADR;TYPE=WORK:Postfach 5;Etage 2;Weg 1;Ort;;12345;DE");
    assert_eq!(c.addresses[0].street, "Postfach 5, Etage 2, Weg 1");
}

#[test]
fn x_ablabel_used_as_label() {
    let c = map_vcard("carddav", &fixture("icloud_v3_labels"), "x.vcf").unwrap();
    assert_eq!(c.addresses[0].label, "home");
    assert_eq!(c.addresses[0].country, "AT");
    assert_eq!(c.addresses[1].label, "büro");
}

#[test]
fn x_ablabel_system_wrapper_is_stripped() {
    let c = card("item1.ADR:;;Weg 1;Ort;;12345;DE\r\nitem1.X-ABLabel:_$!<Work>!$_");
    assert_eq!(c.addresses[0].label, "work");
}

#[test]
fn group_card_skipped() {
    assert!(map_vcard("carddav", &fixture("icloud_group"), "g.vcf").is_none());
}

#[test]
fn no_uid_uses_fallback() {
    let raw = "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Ohne Uid\r\nN:Uid;Ohne;;;\r\nEND:VCARD\r\n";
    let c = map_vcard("carddav", raw, "karten/a.vcf").unwrap();
    assert_eq!(c.reference.external_id, "karten/a.vcf");
}

#[test]
fn nextcloud_v4_is_read() {
    let c = map_vcard("carddav", &fixture("nextcloud_v4"), "n.vcf").unwrap();
    assert_eq!(
        c.reference.external_id,
        "urn:uuid:4fbe8971-0bc3-424c-9c26-36c3e1eff6b1"
    );
    assert_eq!(c.organization, "Muster AG");
    assert_eq!(c.addresses[0].label, "work");
    assert_eq!(c.addresses[0].country, "CH");
    assert_eq!(c.emails[0].label, "work");
}

#[test]
fn garbage_is_none() {
    assert!(map_vcard("carddav", "kein vcard", "f").is_none());
}

#[test]
fn fn_only_card_uses_fn_as_family_name_fallback() {
    let raw = "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Nur Anzeigename\r\nUID:U\r\nEND:VCARD\r\n";
    let c = map_vcard("carddav", raw, "f").unwrap();
    assert_eq!(c.given_name, "");
    assert_eq!(c.family_name, "Nur Anzeigename");
}
