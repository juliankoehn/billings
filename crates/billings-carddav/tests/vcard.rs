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

#[test]
fn card_without_person_and_company_is_skipped() {
    let raw = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:E-1\r\nEMAIL:x@example.org\r\nEND:VCARD\r\n";
    assert!(map_vcard("carddav", raw, "f").is_none());
}

#[test]
fn pref_comes_before_work() {
    let c = card(
        "EMAIL;TYPE=WORK:work@example.org\r\nEMAIL;TYPE=HOME;TYPE=pref:home@example.org\r\nADR;TYPE=WORK:;;A 1;Ort;;1;DE\r\nADR;TYPE=HOME;TYPE=pref:;;B 2;Ort;;1;DE",
    );
    assert_eq!(c.emails[0].address, "home@example.org");
    assert_eq!(c.emails[1].address, "work@example.org");
    assert_eq!(c.addresses[0].street, "B 2");
}

#[test]
fn v4_pref_param_and_work_fallback() {
    let raw = "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:A B\r\nUID:P\r\nEMAIL;TYPE=home:h@example.org\r\nEMAIL;TYPE=work:w@example.org\r\nEMAIL;PREF=1:p@example.org\r\nEND:VCARD\r\n";
    let c = map_vcard("carddav", raw, "f").unwrap();
    let a: Vec<_> = c.emails.iter().map(|e| e.address.as_str()).collect();
    assert_eq!(a, ["p@example.org", "w@example.org", "h@example.org"]);
}

#[test]
fn v4_kind_group_is_skipped() {
    let raw = "BEGIN:VCARD\r\nVERSION:4.0\r\nKIND:group\r\nFN:Team\r\nUID:G\r\nEND:VCARD\r\n";
    assert!(map_vcard("carddav", raw, "f").is_none());
}

#[test]
fn multi_part_components_are_joined() {
    let raw = "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Max Moritz Müller\r\nN:Müller,Lüdenscheidt;Max,Moritz;;;\r\nUID:M-1\r\nADR;TYPE=WORK:;;Hauptstr. 1,Hinterhaus;Köln;;50667;Deutschland\r\nEND:VCARD\r\n";
    let c = map_vcard("carddav", raw, "m.vcf").unwrap();
    assert_eq!(c.family_name, "Müller Lüdenscheidt");
    assert_eq!(c.given_name, "Max Moritz");
    assert_eq!(c.addresses[0].street, "Hauptstr. 1, Hinterhaus");
    assert_eq!(c.addresses[0].city, "Köln");
}

#[test]
fn v4_kind_individual_is_kept() {
    let raw = "BEGIN:VCARD\r\nVERSION:4.0\r\nKIND:individual\r\nFN:Max\r\nN:Muster;Max;;;\r\nUID:I\r\nEND:VCARD\r\n";
    assert!(map_vcard("carddav", raw, "i.vcf").is_some());
}

fn raw_card(body: &str) -> Contact {
    let raw = format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:K-1\r\n{body}\r\nEND:VCARD\r\n");
    map_vcard("carddav", &raw, "f").expect("contact")
}

#[test]
fn person_with_org_and_phones() {
    let c = raw_card(
        "N:Mustermann;Max;;;\r\nFN:Max Mustermann\r\nORG:ACME;\r\nTEL;TYPE=CELL:+49 170 1\r\nTEL;TYPE=WORK,VOICE:+49 431 2",
    );
    assert_eq!(
        (c.given_name.as_str(), c.family_name.as_str()),
        ("Max", "Mustermann")
    );
    assert_eq!(c.organization, "ACME");
    assert!(!c.is_company);
    let phones: Vec<_> = c
        .phones
        .iter()
        .map(|p| (p.label.as_str(), p.number.as_str()))
        .collect();
    assert_eq!(phones, vec![("work", "+49 431 2"), ("cell", "+49 170 1")]);
    let f = c.fields(&c.default_choice());
    assert_eq!(f.first_name, "Max");
    assert_eq!(f.last_name, "Mustermann");
    assert_eq!(f.phone, "+49 431 2");
    assert!(!f.is_company);
}

#[test]
fn apple_show_as_company() {
    let c = raw_card(
        "N:Mustermann;Max;;;\r\nFN:ACME\r\nORG:ACME;\r\nX-ABShowAs:COMPANY\r\nitem1.TEL:+49 431 2\r\nitem1.X-ABLabel:_$!<Mobile>!$_",
    );
    assert!(c.is_company);
    assert!(c.fields(&c.default_choice()).is_company);
    assert_eq!(c.phones[0].label, "mobile");
}

#[test]
fn empty_name_with_org_is_company() {
    let c = raw_card("N:;;;;\r\nFN:ACME\r\nORG:ACME");
    assert_eq!(c.organization, "ACME");
    assert!(c.fields(&c.default_choice()).is_company);
}

#[test]
fn v4_kind_org_and_tel_uri() {
    let raw = "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:K-2\r\nKIND:org\r\nFN:ACME\r\nORG:ACME\r\nTEL;VALUE=uri;TYPE=work:tel:+49-431-2\r\nEND:VCARD\r\n";
    let c = map_vcard("carddav", raw, "f").unwrap();
    assert!(c.is_company);
    assert_eq!(c.phones[0].number, "+49-431-2");
}
