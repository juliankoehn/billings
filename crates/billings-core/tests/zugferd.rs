mod common;
use billings_core::einvoice::{Profile, cii_xml};
use billings_core::model::customer::EInvoiceFormat;
use billings_core::model::settings::{PaymentKind, PaymentMethod};
use common::{TestCore, d, line};
use rust_decimal_macros::dec;
use uuid::Uuid;

fn setup(zugferd: bool) -> TestCore {
    let t = common::core();
    let mut s = t.core.settings().get().unwrap();
    s.company.name = "Beispiel Software GmbH".into();
    s.company.owner_name = "Erika Mustermann".into();
    s.company.street = "Musterweg 5".into();
    s.company.postal_code = "50667".into();
    s.company.city = "Köln".into();
    s.company.phone = "+49 221 123456".into();
    s.company.email = "rechnung@example.com".into();
    s.company.tax_number = "215/5555/1234".into();
    s.company.vat_id = "DE123456789".into();
    s.zugferd = zugferd;
    s.payment_methods = vec![PaymentMethod {
        id: Uuid::now_v7(),
        kind: PaymentKind::Bank,
        label: "Hauptkonto".into(),
        account_holder: "Beispiel Software GmbH".into(),
        iban: "DE02120300000000202051".into(),
        bic: String::new(),
        bank_name: "Testbank".into(),
        paypal_me: String::new(),
        show_qr: true,
        default_on: true,
    }];
    t.core.settings().save(s).unwrap();
    t
}

fn issue(
    t: &TestCore,
    format: EInvoiceFormat,
    leitweg: &str,
) -> billings_core::model::invoice::Invoice {
    let mut input = common::customer_input("Stadt Musterhausen");
    input.e_invoice_format = format;
    input.email = "rechnung@musterhausen.example".into();
    input.leitweg_id = leitweg.into();
    let c = t.core.customers().create(input).unwrap();
    let inv = t
        .core
        .invoices()
        .create_draft(c.id, d(2026, 12, 1))
        .unwrap();
    t.core
        .invoices()
        .update_draft(
            inv.id,
            common::draft_input(&inv, vec![line("Beratung", dec!(4), dec!(180), dec!(19))]),
        )
        .unwrap();
    t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap()
}

fn attachment(pdf: &[u8]) -> (String, String) {
    let doc = lopdf::Document::load_mem(pdf).unwrap();
    let catalog = doc.catalog().unwrap();
    let af = catalog.get(b"AF").unwrap();
    let af = doc.dereference(af).unwrap().1.as_array().unwrap().clone();
    let spec = doc
        .dereference(&af[0])
        .unwrap()
        .1
        .as_dict()
        .unwrap()
        .clone();
    let name = String::from_utf8_lossy(spec.get(b"F").unwrap().as_str().unwrap()).to_string();
    let rel = String::from_utf8_lossy(spec.get(b"AFRelationship").unwrap().as_name().unwrap())
        .to_string();
    let ef = spec.get(b"EF").unwrap().as_dict().unwrap();
    let stream = doc
        .dereference(ef.get(b"F").unwrap())
        .unwrap()
        .1
        .as_stream()
        .unwrap()
        .clone();
    let content = stream
        .decompressed_content()
        .unwrap_or(stream.content.clone());
    (format!("{name}|{rel}"), String::from_utf8(content).unwrap())
}

#[test]
fn issued_pdf_embeds_factur_x_xml() {
    let t = setup(true);
    let inv = issue(&t, EInvoiceFormat::Zugferd, "");
    let pdf = std::fs::read(t.dir.path().join(inv.pdf_file.as_ref().unwrap())).unwrap();
    let (meta, xml) = attachment(&pdf);
    assert_eq!(meta, "factur-x.xml|Alternative");
    assert_eq!(
        xml,
        cii_xml(inv.snapshot.as_ref().unwrap(), Profile::En16931)
    );
    let raw = String::from_utf8_lossy(&pdf);
    assert!(raw.contains("<fx:ConformanceLevel>EN 16931</fx:ConformanceLevel>"));
    assert!(raw.contains("<pdfaSchema:prefix>fx</pdfaSchema:prefix>"));
    assert!(raw.contains("<pdfaid:part>3</pdfaid:part>"));
}

#[test]
fn xrechnung_customer_gets_xrechnung_profile_and_archived_xml() {
    let t = setup(true);
    let inv = issue(&t, EInvoiceFormat::Xrechnung, "04011000-12345-34");
    let snap = inv.snapshot.as_ref().unwrap();
    let pdf = std::fs::read(t.dir.path().join(inv.pdf_file.as_ref().unwrap())).unwrap();
    let (_, xml) = attachment(&pdf);
    assert!(xml.contains("xrechnung_3.0"));
    assert!(
        String::from_utf8_lossy(&pdf)
            .contains("<fx:ConformanceLevel>XRECHNUNG</fx:ConformanceLevel>")
    );
    let archived =
        std::fs::read_to_string(t.dir.path().join(inv.xml_file.as_ref().unwrap())).unwrap();
    assert_eq!(archived, cii_xml(snap, Profile::XRechnung));
    assert!(inv.xml_file.as_ref().unwrap().ends_with("2026-0001.xml"));
}

#[test]
fn xrechnung_requires_leitweg_id_and_contacts() {
    let t = setup(true);
    let mut input = common::customer_input("Stadt Musterhausen");
    input.e_invoice_format = EInvoiceFormat::Xrechnung;
    let c = t.core.customers().create(input).unwrap();
    let inv = t
        .core
        .invoices()
        .create_draft(c.id, d(2026, 12, 1))
        .unwrap();
    t.core
        .invoices()
        .update_draft(
            inv.id,
            common::draft_input(&inv, vec![line("X", dec!(1), dec!(1), dec!(19))]),
        )
        .unwrap();
    let check = t
        .core
        .invoices()
        .issue_check(inv.id, d(2026, 12, 1))
        .unwrap();
    let fields: Vec<_> = check.issues.iter().map(|i| i.field.as_str()).collect();
    assert!(fields.contains(&"buyerReference"), "{fields:?}");
    assert!(fields.contains(&"customer.email"), "{fields:?}");
}

#[test]
fn zugferd_can_be_switched_off() {
    let t = setup(false);
    let inv = issue(&t, EInvoiceFormat::Zugferd, "");
    let pdf = std::fs::read(t.dir.path().join(inv.pdf_file.as_ref().unwrap())).unwrap();
    assert!(!String::from_utf8_lossy(&pdf).contains("factur-x.xml"));
    assert!(inv.xml_file.is_none());
}

#[test]
#[ignore]
fn write_zugferd_sample() {
    let t = setup(true);
    let inv = issue(&t, EInvoiceFormat::Zugferd, "");
    let out = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/einvoice");
    std::fs::create_dir_all(out).unwrap();
    std::fs::copy(
        t.dir.path().join(inv.pdf_file.unwrap()),
        format!("{out}/zugferd-en16931.pdf"),
    )
    .unwrap();
    let inv = issue(&t, EInvoiceFormat::Xrechnung, "04011000-12345-34");
    std::fs::copy(
        t.dir.path().join(inv.pdf_file.unwrap()),
        format!("{out}/zugferd-xrechnung.pdf"),
    )
    .unwrap();

    // Gestaltetes Design mit konvertiertem PDF-Briefpapier muss ebenso gültig bleiben.
    t.core
        .design()
        .set_letterhead(
            billings_core::model::design::LetterheadSlot::First,
            std::path::Path::new(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/letterhead.pdf"
            )),
        )
        .unwrap();
    let mut s = t.core.settings().get().unwrap();
    s.design.layout = billings_core::model::design::Layout::Modern;
    s.design.font = billings_core::model::design::FontChoice::IbmPlexSans;
    s.design.accent = "#0f766e".into();
    s.design.show_footer = false;
    t.core.settings().save(s).unwrap();
    let inv = issue(&t, EInvoiceFormat::Zugferd, "");
    std::fs::copy(
        t.dir.path().join(inv.pdf_file.unwrap()),
        format!("{out}/zugferd-designed.pdf"),
    )
    .unwrap();

    // Abschlag und Schlussrechnung mit Abzügen als ZUGFeRD.
    let t = setup(true);
    let mut input = common::customer_input("Stadt Musterhausen");
    input.e_invoice_format = EInvoiceFormat::Zugferd;
    input.email = "rechnung@musterhausen.example".into();
    let c = t.core.customers().create(input).unwrap();
    let o = t.core.offers().create_draft(c.id, d(2026, 12, 1)).unwrap();
    t.core
        .offers()
        .update_draft(
            o.id,
            common::offer_setup::offer_input(
                &o,
                vec![
                    common::offer_setup::item("Konzept", dec!(10), dec!(100), dec!(19)),
                    common::offer_setup::item("Fachbuch", dec!(1), dec!(200), dec!(7)),
                ],
                Vec::new(),
            ),
        )
        .unwrap();
    t.core.offers().finalize(o.id, d(2026, 12, 1)).unwrap();
    t.core
        .offers()
        .accept(o.id, vec![], d(2026, 12, 1))
        .unwrap();
    let inst = t
        .core
        .offers()
        .create_installment(
            o.id,
            billings_core::model::offer::InstallmentInput {
                label: "Abschlag".into(),
                percent: Some(dec!(30)),
                net: None,
                service_time: billings_core::model::invoice::ServiceTime::Date {
                    date: d(2026, 12, 1),
                },
            },
            d(2026, 12, 1),
        )
        .unwrap();
    let inst = t.core.invoices().issue(inst.id, d(2026, 12, 1)).unwrap();
    std::fs::copy(
        t.dir.path().join(inst.pdf_file.clone().unwrap()),
        format!("{out}/zugferd-installment.pdf"),
    )
    .unwrap();
    t.core
        .invoices()
        .mark_paid(inst.id, d(2026, 12, 2))
        .unwrap();
    let fin = t
        .core
        .offers()
        .create_final_invoice(o.id, d(2026, 12, 3))
        .unwrap();
    let fin = t.core.invoices().issue(fin.id, d(2026, 12, 3)).unwrap();
    std::fs::copy(
        t.dir.path().join(fin.pdf_file.unwrap()),
        format!("{out}/zugferd-final.pdf"),
    )
    .unwrap();

    // Projektreferenz (BT-11) in ZUGFeRD und XRechnung.
    for (format, leitweg, file) in [
        (EInvoiceFormat::Zugferd, "", "zugferd-project.pdf"),
        (
            EInvoiceFormat::Xrechnung,
            "04011000-12345-34",
            "zugferd-xrechnung-project.pdf",
        ),
    ] {
        let mut input = common::customer_input("Stadt Musterhausen");
        input.e_invoice_format = format;
        input.email = "rechnung@musterhausen.example".into();
        input.leitweg_id = leitweg.into();
        let c = t.core.customers().create(input).unwrap();
        let p = t
            .core
            .projects()
            .create(billings_core::model::project::ProjectInput {
                customer_id: c.id,
                name: "Website-Relaunch".into(),
                number: "P-7".into(),
                ..Default::default()
            })
            .unwrap();
        let inv = common::draft_with(
            &t,
            c.id,
            Some(p.id),
            vec![line("Beratung", dec!(4), dec!(180), dec!(19))],
        );
        let inv = t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
        std::fs::copy(
            t.dir.path().join(inv.pdf_file.unwrap()),
            format!("{out}/{file}"),
        )
        .unwrap();
    }

    // Abgerechnete Zeit mit Stundennachweis als zusätzlicher Seite (PDF/A muss gültig bleiben).
    let c = t
        .core
        .customers()
        .create(common::customer_input("Zeitkunde GmbH"))
        .unwrap();
    let p = t
        .core
        .projects()
        .create(billings_core::model::project::ProjectInput {
            customer_id: c.id,
            name: "Wartung".into(),
            billing_increment_minutes: 15,
            ..Default::default()
        })
        .unwrap();
    let ids: Vec<_> = [(3, 95, "Updates"), (4, 40, "Backup prüfen")]
        .into_iter()
        .map(|(day, minutes, note)| {
            t.core
                .time()
                .create(billings_core::model::time::TimeEntryInput {
                    project_id: p.id,
                    date: d(2026, 11, day),
                    minutes,
                    note: note.into(),
                    article_id: None,
                    billable: true,
                    quantity: None,
                })
                .unwrap()
                .id
        })
        .collect();
    let inv = t
        .core
        .time()
        .bill(
            billings_core::model::time::BillHoursInput {
                project_id: p.id,
                entry_ids: ids,
                grouping: billings_core::model::time::BillGrouping::PerEntry,
                draft_id: None,
                title: Some("Wartung".into()),
                unit_price: Some(dec!(90)),
                tax_rate: None,
                time_report: true,
                overrides: Vec::new(),
            },
            d(2026, 12, 1),
        )
        .unwrap();
    let inv = t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    std::fs::copy(
        t.dir.path().join(inv.pdf_file.unwrap()),
        format!("{out}/zugferd-time-report.pdf"),
    )
    .unwrap();
}
