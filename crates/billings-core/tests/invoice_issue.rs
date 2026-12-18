mod common;
use billings_core::error::CoreError;
use billings_core::model::invoice::{InvoiceKind, InvoiceStatus};
use billings_core::tax::TaxMode;
use common::{TestCore, d, line};
use rust_decimal_macros::dec;
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn setup() -> TestCore {
    let t = common::core();
    let mut s = t.core.settings().get().unwrap();
    s.company.name = "Julian Köhn Software".into();
    s.company.street = "Musterweg 5".into();
    s.company.postal_code = "50667".into();
    s.company.city = "Köln".into();
    s.company.tax_number = "215/5555/1234".into();
    s.payment_methods = vec![billings_core::model::settings::PaymentMethod {
        id: Uuid::now_v7(),
        kind: billings_core::model::settings::PaymentKind::Bank,
        label: "Hauptkonto".into(),
        account_holder: "Julian Köhn".into(),
        iban: "DE02120300000000202051".into(),
        bic: String::new(),
        bank_name: "Testbank".into(),
        paypal_me: String::new(),
        show_qr: true,
        default_on: true,
    }];
    t.core.settings().save(s).unwrap();
    t.core.settings().set_next_number(43).unwrap();
    t
}

fn draft(t: &TestCore, date: chrono::NaiveDate) -> Uuid {
    let c = t
        .core
        .customers()
        .list(None)
        .unwrap()
        .into_iter()
        .next()
        .map(|c| c.id)
        .unwrap_or_else(|| {
            t.core
                .customers()
                .create(common::customer_input("ACME GmbH"))
                .unwrap()
                .id
        });
    let inv = t.core.invoices().create_draft(c, date).unwrap();
    let mut input = common::draft_input(
        &inv,
        vec![line("Entwicklung", dec!(1), dec!(1000), dec!(19))],
    );
    input.invoice_date = date;
    t.core.invoices().update_draft(inv.id, input).unwrap().id
}

#[test]
fn issue_assigns_number_and_locks() {
    let t = setup();
    let id = draft(&t, d(2026, 12, 1));
    let inv = t.core.invoices().issue(id, d(2026, 12, 1)).unwrap();
    assert_eq!(inv.number.as_deref(), Some("2026-0043"));
    assert_eq!(inv.status, InvoiceStatus::Issued);
    assert!(inv.issued_at.is_some());
    let file = t.dir.path().join(inv.pdf_file.as_ref().unwrap());
    assert!(file.ends_with("invoices/2026/2026-0043.pdf"));
    let bytes = std::fs::read(&file).unwrap();
    assert_eq!(
        inv.pdf_sha256.as_deref().unwrap(),
        hex::encode(Sha256::digest(&bytes))
    );
    assert_eq!(t.core.settings().sequence().unwrap().next_number, 44);
    let again = t.core.invoices().get(id).unwrap();
    let r = t
        .core
        .invoices()
        .update_draft(id, common::draft_input(&again, vec![]));
    assert!(matches!(r, Err(CoreError::NotDraft)));
    assert!(matches!(
        t.core.invoices().delete_draft(id),
        Err(CoreError::NotDraft)
    ));
}

#[test]
fn issue_twice_fails_and_consumes_one_number() {
    let t = setup();
    let id = draft(&t, d(2026, 12, 1));
    t.core.invoices().issue(id, d(2026, 12, 1)).unwrap();
    assert!(matches!(
        t.core.invoices().issue(id, d(2026, 12, 1)),
        Err(CoreError::NotDraft)
    ));
    assert_eq!(t.core.settings().sequence().unwrap().next_number, 44);
}

#[cfg(unix)]
#[test]
fn issue_rolls_back_when_pdf_write_fails() {
    use std::os::unix::fs::PermissionsExt;
    let t = setup();
    let id = draft(&t, d(2026, 12, 1));
    let dir = t.dir.path().join("invoices");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    let r = t.core.invoices().issue(id, d(2026, 12, 1));
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(r, Err(CoreError::Io(_))), "{r:?}");
    let inv = t.core.invoices().get(id).unwrap();
    assert_eq!(inv.status, InvoiceStatus::Draft);
    assert_eq!(inv.number, None);
    assert_eq!(t.core.settings().sequence().unwrap().next_number, 43);
    assert!(t.core.invoices().issue(id, d(2026, 12, 1)).is_ok());
}

#[test]
fn snapshot_survives_customer_edit() {
    let t = setup();
    let id = draft(&t, d(2026, 12, 1));
    let issued = t.core.invoices().issue(id, d(2026, 12, 1)).unwrap();
    let mut input = common::customer_input("ACME Neu GmbH");
    input.city = "Hamburg".into();
    t.core
        .customers()
        .update(issued.customer_id, input)
        .unwrap();
    let mut s = t.core.settings().get().unwrap();
    s.company.name = "Anderer Name".into();
    t.core.settings().save(s).unwrap();

    let inv = t.core.invoices().get(id).unwrap();
    let snap = inv.snapshot.unwrap();
    assert_eq!(snap.buyer.city, "Berlin");
    assert_eq!(snap.seller.name, "Julian Köhn Software");
    assert_eq!(inv.customer_name, "ACME GmbH");
    assert_eq!(inv.pdf_sha256, issued.pdf_sha256);
    let preview = t.core.invoices().preview_pdf(id).unwrap();
    assert_eq!(
        preview,
        std::fs::read(t.dir.path().join(inv.pdf_file.unwrap())).unwrap()
    );
}

#[test]
fn issue_blocks_missing_mandatory_fields() {
    let t = setup();
    let mut s = t.core.settings().get().unwrap();
    s.company.tax_number = String::new();
    t.core.settings().save(s).unwrap();
    let id = draft(&t, d(2026, 12, 1));
    match t.core.invoices().issue(id, d(2026, 12, 1)) {
        Err(CoreError::Validation(i)) => {
            assert!(i.iter().any(|i| i.field == "company.taxNumber"), "{i:?}")
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(t.core.settings().sequence().unwrap().next_number, 43);
}

#[test]
fn issue_blocks_empty_invoice() {
    let t = setup();
    let c = t
        .core
        .customers()
        .create(common::customer_input("ACME"))
        .unwrap();
    let inv = t
        .core
        .invoices()
        .create_draft(c.id, d(2026, 12, 1))
        .unwrap();
    let check = t
        .core
        .invoices()
        .issue_check(inv.id, d(2026, 12, 1))
        .unwrap();
    assert!(check.issues.iter().any(|i| i.field == "lines"));
}

#[test]
fn reverse_charge_requires_own_vat_id() {
    let t = setup();
    let mut input = common::customer_input("EU Ltd");
    input.tax_mode = TaxMode::EuReverseCharge;
    input.vat_id = "ATU12345678".into();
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
    assert!(
        check.issues.iter().any(|i| i.field == "company.vatId"),
        "{:?}",
        check.issues
    );
}

#[test]
fn yearly_reset() {
    let t = setup();
    let mut s = t.core.settings().get().unwrap();
    s.yearly_reset = true;
    t.core.settings().save(s).unwrap();
    t.core.settings().set_next_number(57).unwrap();
    let first = draft(&t, d(2026, 12, 30));
    assert_eq!(
        t.core
            .invoices()
            .issue(first, d(2026, 12, 30))
            .unwrap()
            .number
            .as_deref(),
        Some("2026-0057")
    );
    let second = draft(&t, d(2027, 1, 2));
    assert_eq!(
        t.core
            .invoices()
            .issue(second, d(2027, 1, 2))
            .unwrap()
            .number
            .as_deref(),
        Some("2027-0001")
    );
    assert_eq!(t.core.settings().sequence().unwrap().next_number, 2);
}

#[test]
fn no_reset_keeps_counting_across_years() {
    let t = setup();
    let first = draft(&t, d(2026, 12, 30));
    t.core.invoices().issue(first, d(2026, 12, 30)).unwrap();
    let second = draft(&t, d(2027, 1, 2));
    assert_eq!(
        t.core
            .invoices()
            .issue(second, d(2027, 1, 2))
            .unwrap()
            .number
            .as_deref(),
        Some("2027-0044")
    );
}

#[test]
fn issue_check_warns_earlier_date() {
    let t = setup();
    let first = draft(&t, d(2026, 12, 5));
    t.core.invoices().issue(first, d(2026, 12, 5)).unwrap();
    let second = draft(&t, d(2026, 12, 3));
    let check = t
        .core
        .invoices()
        .issue_check(second, d(2026, 12, 6))
        .unwrap();
    assert!(check.issues.is_empty(), "{:?}", check.issues);
    assert_eq!(check.earlier_than_last_issued, Some(d(2026, 12, 5)));
    assert!(check.invoice_date_in_past);
    assert!(t.core.invoices().issue(second, d(2026, 12, 6)).is_ok());
}

#[test]
fn cancel_creates_negative_cancellation() {
    let t = setup();
    let id = draft(&t, d(2026, 12, 1));
    t.core.invoices().issue(id, d(2026, 12, 1)).unwrap();
    let storno = t.core.invoices().cancel(id, d(2026, 12, 10)).unwrap();
    assert_eq!(storno.kind, InvoiceKind::Cancellation);
    assert_eq!(storno.status, InvoiceStatus::Issued);
    assert_eq!(storno.number.as_deref(), Some("2026-0044"));
    assert_eq!(storno.totals.gross_total, dec!(-1190.00));
    assert_eq!(storno.cancels_id, Some(id));
    assert_eq!(
        storno.snapshot.as_ref().unwrap().cancels_number.as_deref(),
        Some("2026-0043")
    );
    assert_eq!(storno.invoice_date, d(2026, 12, 10));
    let original = t.core.invoices().get(id).unwrap();
    assert_eq!(original.status, InvoiceStatus::Cancelled);
    assert_eq!(original.cancelled_by_id, Some(storno.id));
    assert!(t.core.invoices().cancel(id, d(2026, 12, 10)).is_err());
    assert!(
        t.core
            .invoices()
            .cancel(storno.id, d(2026, 12, 10))
            .is_err()
    );
}

#[test]
fn paid_roundtrip() {
    let t = setup();
    let id = draft(&t, d(2026, 12, 1));
    assert!(matches!(
        t.core.invoices().mark_paid(id, d(2026, 12, 2)),
        Err(CoreError::Validation(_))
    ));
    t.core.invoices().issue(id, d(2026, 12, 1)).unwrap();
    let paid = t.core.invoices().mark_paid(id, d(2026, 12, 9)).unwrap();
    assert_eq!(paid.status, InvoiceStatus::Paid);
    assert_eq!(paid.paid_on, Some(d(2026, 12, 9)));
    let unpaid = t.core.invoices().mark_unpaid(id).unwrap();
    assert_eq!(unpaid.status, InvoiceStatus::Issued);
    assert_eq!(unpaid.paid_on, None);
}

#[test]
fn zero_rate_requires_exemption_note() {
    let t = setup();
    let c = t
        .core
        .customers()
        .create(common::customer_input("ACME"))
        .unwrap();
    let inv = t
        .core
        .invoices()
        .create_draft(c.id, d(2026, 12, 1))
        .unwrap();
    t.core
        .invoices()
        .update_draft(
            inv.id,
            common::draft_input(&inv, vec![line("X", dec!(1), dec!(10), dec!(0))]),
        )
        .unwrap();
    let check = t
        .core
        .invoices()
        .issue_check(inv.id, d(2026, 12, 1))
        .unwrap();
    assert!(
        check.issues.iter().any(|i| i.field == "notes.zeroRate"),
        "{:?}",
        check.issues
    );
    let mut s = t.core.settings().get().unwrap();
    s.notes.zero_rate = "Steuerfrei nach § 4 Nr. 21 UStG.".into();
    t.core.settings().save(s).unwrap();
    let issued = t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    assert_eq!(
        issued.snapshot.unwrap().tax_note.as_deref(),
        Some("Steuerfrei nach § 4 Nr. 21 UStG.")
    );
}

#[test]
fn yearly_reset_does_not_restart_for_previous_year_dates() {
    let t = setup();
    let mut s = t.core.settings().get().unwrap();
    s.yearly_reset = true;
    t.core.settings().save(s).unwrap();
    let jan = draft(&t, d(2027, 1, 3));
    assert_eq!(
        t.core
            .invoices()
            .issue(jan, d(2027, 1, 3))
            .unwrap()
            .number
            .as_deref(),
        Some("2027-0043")
    );
    let late_dec = draft(&t, d(2026, 12, 30));
    assert_eq!(
        t.core
            .invoices()
            .issue(late_dec, d(2027, 1, 4))
            .unwrap()
            .number
            .as_deref(),
        Some("2026-0044")
    );
    let next = draft(&t, d(2027, 1, 5));
    assert_eq!(
        t.core
            .invoices()
            .issue(next, d(2027, 1, 5))
            .unwrap()
            .number
            .as_deref(),
        Some("2027-0045")
    );
}

#[test]
fn yearly_reset_requires_year_in_pattern() {
    let t = setup();
    let mut s = t.core.settings().get().unwrap();
    s.yearly_reset = true;
    s.number_format = "RE-{NNNN}".into();
    match t.core.settings().save(s) {
        Err(CoreError::Validation(i)) => assert_eq!(i[0].field, "yearlyReset"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn paid_date_cannot_precede_invoice_date() {
    let t = setup();
    let id = draft(&t, d(2026, 12, 1));
    t.core.invoices().issue(id, d(2026, 12, 1)).unwrap();
    match t.core.invoices().mark_paid(id, d(2026, 11, 30)) {
        Err(CoreError::Validation(i)) => assert_eq!(i[0].field, "paidOn"),
        other => panic!("{other:?}"),
    }
    assert!(t.core.invoices().mark_paid(id, d(2026, 12, 1)).is_ok());
}

#[test]
fn duplicate_of_cancelled_invoice_keeps_period() {
    let t = setup();
    let id = draft(&t, d(2026, 12, 1));
    t.core.invoices().issue(id, d(2026, 12, 1)).unwrap();
    t.core.invoices().cancel(id, d(2026, 12, 2)).unwrap();
    let copy = t.core.invoices().duplicate(id, d(2026, 12, 2)).unwrap();
    let orig = t.core.invoices().get(id).unwrap();
    assert_eq!(copy.service_time, orig.service_time);
}

#[test]
fn issued_preview_uses_logo_from_issue_time() {
    let t = setup();
    let logo = t.dir.path().join("a.png");
    std::fs::write(
        &logo,
        std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../apps/desktop/src-tauri/icons/32x32.png"
        ))
        .unwrap(),
    )
    .unwrap();
    t.core.settings().set_logo(&logo).unwrap();
    let id = draft(&t, d(2026, 12, 1));
    let issued = t.core.invoices().issue(id, d(2026, 12, 1)).unwrap();
    assert!(issued.snapshot.as_ref().unwrap().logo.is_some());
    std::fs::remove_file(t.dir.path().join("logo.png")).unwrap();
    let pages = t.core.invoices().preview_svg(id).unwrap();
    assert!(
        pages[0].contains("<image"),
        "logo missing from issued preview"
    );
}

#[test]
fn list_links_invoice_and_cancellation() {
    let t = setup();
    let id = draft(&t, d(2026, 12, 1));
    t.core.invoices().issue(id, d(2026, 12, 1)).unwrap();
    let storno = t.core.invoices().cancel(id, d(2026, 12, 2)).unwrap();
    let list = t.core.invoices().list(None).unwrap();
    let orig = list.iter().find(|i| i.id == id).unwrap();
    let st = list.iter().find(|i| i.id == storno.id).unwrap();
    assert_eq!(orig.related_id, Some(storno.id));
    assert_eq!(orig.related_number.as_deref(), Some("2026-0044"));
    assert_eq!(st.related_id, Some(id));
    assert_eq!(st.related_number.as_deref(), Some("2026-0043"));
}

#[test]
fn issued_pdf_can_be_exported_to_a_chosen_path() {
    let t = setup();
    let id = draft(&t, d(2026, 12, 1));
    let target = t.dir.path().join("export/Rechnung-2026-0043.pdf");
    assert!(matches!(
        t.core.invoices().export_pdf(id, &target),
        Err(CoreError::Validation(_))
    ));
    let issued = t.core.invoices().issue(id, d(2026, 12, 1)).unwrap();
    t.core.invoices().export_pdf(id, &target).unwrap();
    assert_eq!(
        std::fs::read(&target).unwrap(),
        std::fs::read(t.dir.path().join(issued.pdf_file.unwrap())).unwrap()
    );
    assert_eq!(
        t.core.invoices().suggested_file_name(id).unwrap(),
        "Rechnung-2026-0043.pdf"
    );
}

mod design {
    use super::*;
    use base64::Engine;
    use billings_core::model::design::{FontChoice, Layout, LetterheadSlot};
    use billings_core::model::invoice::InvoiceSnapshot;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures")).join(name)
    }

    fn set_design(t: &TestCore, layout: Layout, font: FontChoice) {
        let mut s = t.core.settings().get().unwrap();
        s.design.layout = layout;
        s.design.font = font;
        t.core.settings().save(s).unwrap();
    }

    fn asset_b64(t: &TestCore, slot: LetterheadSlot) -> String {
        let s = t.core.settings().get().unwrap();
        let r = match slot {
            LetterheadSlot::First => s.design.letterhead_first,
            LetterheadSlot::Following => s.design.letterhead_following,
        }
        .unwrap();
        let bytes = t.core.design().load_asset(&r).unwrap();
        base64::engine::general_purpose::STANDARD.encode(&bytes)[..60].to_string()
    }

    fn long_draft(t: &TestCore) -> Uuid {
        let id = draft(t, d(2026, 12, 1));
        let inv = t.core.invoices().get(id).unwrap();
        let lines = (1..=40)
            .map(|i| line(&format!("Position {i}"), dec!(1), dec!(100), dec!(19)))
            .collect();
        t.core
            .invoices()
            .update_draft(id, common::draft_input(&inv, lines))
            .unwrap()
            .id
    }

    #[test]
    fn issued_invoice_keeps_design_after_settings_change() {
        let t = setup();
        set_design(&t, Layout::Modern, FontChoice::Lato);
        let id = draft(&t, d(2026, 12, 1));
        let issued = t.core.invoices().issue(id, d(2026, 12, 1)).unwrap();
        let before = t.core.invoices().preview_svg(id).unwrap();
        assert_eq!(
            issued.snapshot.unwrap().design.unwrap().layout,
            Layout::Modern
        );
        set_design(&t, Layout::Minimal, FontChoice::LibreBaskerville);
        assert_eq!(t.core.invoices().preview_svg(id).unwrap(), before);
    }

    #[test]
    fn draft_preview_follows_current_design() {
        let t = setup();
        let id = draft(&t, d(2026, 12, 1));
        let classic = t.core.invoices().preview_svg(id).unwrap();
        set_design(&t, Layout::Modern, FontChoice::SourceSans3);
        assert_ne!(t.core.invoices().preview_svg(id).unwrap(), classic);
    }

    #[test]
    fn old_snapshot_without_design_renders() {
        let t = setup();
        let id = draft(&t, d(2026, 12, 1));
        let issued = t.core.invoices().issue(id, d(2026, 12, 1)).unwrap();
        let mut v = serde_json::to_value(issued.snapshot.unwrap()).unwrap();
        v.as_object_mut().unwrap().remove("design");
        v.as_object_mut().unwrap().remove("letterheads");
        let snap: InvoiceSnapshot = serde_json::from_value(v).unwrap();
        assert!(snap.design.is_none() && snap.letterheads.is_none());
        billings_core::pdf::render_pdf(&snap, None, false).unwrap();
    }

    #[test]
    fn letterhead_pages() {
        let t = setup();
        t.core
            .design()
            .set_letterhead(LetterheadSlot::First, &fixture("letterhead-rgb.jpg"))
            .unwrap();
        let first = asset_b64(&t, LetterheadSlot::First);
        let id = long_draft(&t);
        let pages = t.core.invoices().preview_svg(id).unwrap();
        assert!(pages.len() >= 2, "expected several pages");
        assert!(
            pages.iter().all(|p| p.contains(&first)),
            "first letterhead on all pages"
        );

        t.core
            .design()
            .set_letterhead(LetterheadSlot::Following, &fixture("letterhead-cmyk.jpg"))
            .unwrap();
        let following = asset_b64(&t, LetterheadSlot::Following);
        let pages = t.core.invoices().preview_svg(id).unwrap();
        assert!(pages[0].contains(&first) && !pages[0].contains(&following));
        assert!(pages[1].contains(&following) && !pages[1].contains(&first));
    }

    #[test]
    fn issued_pdf_with_letterhead_is_pdfa_and_zugferd() {
        let t = setup();
        t.core
            .design()
            .set_letterhead(LetterheadSlot::First, &fixture("letterhead.pdf"))
            .unwrap();
        let id = draft(&t, d(2026, 12, 1));
        let issued = t.core.invoices().issue(id, d(2026, 12, 1)).unwrap();
        let snap = issued.snapshot.unwrap();
        assert!(snap.letterheads.unwrap().first.is_some());
        let pdf = std::fs::read(t.dir.path().join(issued.pdf_file.unwrap())).unwrap();
        let raw = String::from_utf8_lossy(&pdf);
        assert!(raw.contains("pdfaid:part>3") || raw.contains("pdfaid:part=\"3\""));
        assert!(raw.contains("factur-x.xml"));
    }

    #[test]
    fn issued_preview_survives_deleted_asset_file() {
        let t = setup();
        t.core
            .design()
            .set_letterhead(LetterheadSlot::First, &fixture("letterhead-rgb.jpg"))
            .unwrap();
        let first = asset_b64(&t, LetterheadSlot::First);
        let id = draft(&t, d(2026, 12, 1));
        t.core.invoices().issue(id, d(2026, 12, 1)).unwrap();
        std::fs::remove_dir_all(t.dir.path().join("assets")).unwrap();
        let pages = t.core.invoices().preview_svg(id).unwrap();
        assert!(pages[0].contains(&first));
    }

    #[test]
    fn cancellation_freezes_current_design() {
        let t = setup();
        let id = draft(&t, d(2026, 12, 1));
        t.core.invoices().issue(id, d(2026, 12, 1)).unwrap();
        set_design(&t, Layout::Compact, FontChoice::Barlow);
        let storno = t.core.invoices().cancel(id, d(2026, 12, 2)).unwrap();
        assert_eq!(storno.kind, InvoiceKind::Cancellation);
        assert_eq!(
            storno.snapshot.unwrap().design.unwrap().layout,
            Layout::Compact
        );
    }

    #[test]
    fn issuing_with_missing_letterhead_file_fails_clearly() {
        let t = setup();
        t.core
            .design()
            .set_letterhead(LetterheadSlot::First, &fixture("letterhead-rgb.jpg"))
            .unwrap();
        let id = draft(&t, d(2026, 12, 1));
        std::fs::remove_dir_all(t.dir.path().join("assets")).unwrap();
        assert!(
            t.core.invoices().preview_svg(id).is_ok(),
            "draft preview stays lenient"
        );
        match t.core.invoices().issue(id, d(2026, 12, 1)) {
            Err(CoreError::Validation(i)) => {
                assert_eq!(i[0].field, "design.letterheadFirst");
                assert!(
                    i[0].message.starts_with("Briefpapier-Datei fehlt"),
                    "{}",
                    i[0].message
                );
            }
            other => panic!("expected validation error, got {other:?}"),
        }
        assert_eq!(
            t.core.invoices().get(id).unwrap().status,
            InvoiceStatus::Draft
        );
    }
}

#[test]
fn xrechnung_issues_name_the_current_settings_section() {
    let t = setup();
    let mut input = common::customer_input("Behörde");
    input.e_invoice_format = billings_core::model::customer::EInvoiceFormat::Xrechnung;
    input.email = "einkauf@example.org".into();
    let c = t.core.customers().create(input).unwrap();
    let inv = t
        .core
        .invoices()
        .create_draft(c.id, d(2026, 12, 1))
        .unwrap();
    let check = t
        .core
        .invoices()
        .issue_check(inv.id, d(2026, 12, 1))
        .unwrap();
    for field in ["company.email", "company.phone"] {
        let issue = check
            .issues
            .iter()
            .find(|i| i.field == field)
            .unwrap_or_else(|| panic!("{field}: {:?}", check.issues));
        assert!(
            issue.message.contains("(Einstellungen → Unternehmen)"),
            "{}",
            issue.message
        );
    }
}
