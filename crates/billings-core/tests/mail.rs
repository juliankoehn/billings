mod common;
use billings_core::error::CoreError;
use billings_core::mail::commands::{
    apple_mail_script, outlook_mac_script, outlook_windows_args, thunderbird_args, xdg_email_args,
};
use billings_core::mail::contract::assert_mail_client_contract;
use billings_core::mail::memory::MemoryMail;
use billings_core::mail::template::render;
use billings_core::mail::{MailAccount, MailDraft, MailSettings};
use billings_core::model::offer::{OfferInput, OfferLineInput, OfferLineKind};
use common::{d, line};
use rust_decimal_macros::dec;
use std::path::PathBuf;

fn draft() -> MailDraft {
    MailDraft {
        to: vec!["kunde@example.de".into()],
        subject: "Rechnung \"2026-0043\"".into(),
        body: "Hallo,\n\nanbei die Rechnung.\\Gruß".into(),
        attachment: PathBuf::from("/tmp/Rechnung 2026-0043.pdf"),
        account: None,
    }
}

// --- Vorlage ---

#[test]
fn render_replaces_known_and_keeps_unknown_placeholders() {
    let vars = [
        ("Nummer", "2026-0001".to_string()),
        ("Kunde", "ACME".into()),
    ];
    assert_eq!(
        render("Re {Nummer} an {Kunde} {Unbekannt} {", &vars),
        "Re 2026-0001 an ACME {Unbekannt} {"
    );
}

#[test]
fn render_does_not_expand_inside_values() {
    let vars = [("Kunde", "{Nummer}".to_string()), ("Nummer", "X".into())];
    assert_eq!(render("{Kunde}", &vars), "{Nummer}");
}

// --- Befehlsbau ---

#[test]
fn apple_script_escapes_and_attaches() {
    let s = apple_mail_script(&draft());
    assert!(s.contains(r#""Rechnung \"2026-0043\"""#), "{s}");
    assert!(s.contains(r#"" & linefeed & "#), "{s}");
    assert!(s.contains(r"anbei die Rechnung.\\Gruß"), "{s}");
    assert!(
        s.contains(r#"POSIX file "/tmp/Rechnung 2026-0043.pdf""#),
        "{s}"
    );
    assert!(s.contains(r#"address:"kunde@example.de""#), "{s}");
    assert!(!s.contains("send"), "darf nie senden: {s}");
    assert!(!s.contains("sender"));
}

#[test]
fn apple_script_sets_sender_for_account() {
    let mut d = draft();
    d.account = Some("ich@example.de".into());
    assert!(apple_mail_script(&d).contains(r#"set sender of m to "ich@example.de""#));
}

#[test]
fn outlook_mac_script_never_sends() {
    let s = outlook_mac_script(&draft());
    assert!(s.contains("Microsoft Outlook"));
    assert!(s.contains("open m"));
    assert!(!s.contains(" send"));
    assert!(s.contains("kunde@example.de"));
}

#[test]
fn outlook_windows_args_encode_values() {
    let a = outlook_windows_args(&draft());
    assert_eq!(a[0], "/c");
    assert_eq!(a[1], "ipm.note");
    assert_eq!(a[2], "/m");
    assert!(a[3].starts_with("kunde@example.de&subject=Rechnung%20%222026-0043%22&body="));
    assert!(a[3].contains("%0D%0A%0D%0Aanbei"));
    assert!(!a[3].contains('\n'));
    assert_eq!(a[4], "/a");
    assert_eq!(a[5], "/tmp/Rechnung 2026-0043.pdf");
}

#[test]
fn xdg_email_args_pass_each_part_separately() {
    let a = xdg_email_args(&draft());
    assert_eq!(
        a,
        vec![
            "--utf8",
            "--subject",
            "Rechnung \"2026-0043\"",
            "--body",
            "Hallo,\n\nanbei die Rechnung.\\Gruß",
            "--attach",
            "/tmp/Rechnung 2026-0043.pdf",
            "kunde@example.de"
        ]
    );
}

#[test]
fn thunderbird_args_quote_values() {
    let mut d = draft();
    d.subject = "Rechnung 'X'".into();
    let a = thunderbird_args(&d);
    assert_eq!(a[0], "-compose");
    assert!(a[1].contains("to='kunde@example.de'"), "{}", a[1]);
    assert!(a[1].contains("subject='Rechnung %27X%27'"), "{}", a[1]);
    assert!(a[1].contains("body='Hallo,%0A%0Aanbei"), "{}", a[1]);
    assert!(
        a[1].contains("attachment='file:///tmp/Rechnung%202026-0043.pdf'"),
        "{}",
        a[1]
    );
}

// --- Adaptervertrag ---

#[test]
fn memory_adapter_fulfils_contract() {
    let m = MemoryMail::new(
        "memory",
        vec![MailAccount {
            id: "ich@example.de".into(),
            label: "ich@example.de".into(),
        }],
    );
    assert_mail_client_contract(&m);
}

// --- Service ---

fn issuing_core() -> common::TestCore {
    let t = common::core();
    let mut s = t.core.settings().get().unwrap();
    s.company.name = "Julian Köhn Software".into();
    s.company.street = "Musterweg 5".into();
    s.company.postal_code = "50667".into();
    s.company.city = "Köln".into();
    s.company.tax_number = "215/5555/1234".into();
    s.payment_methods = vec![billings_core::model::settings::PaymentMethod {
        id: uuid::Uuid::now_v7(),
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
    t
}

fn setup() -> (common::TestCore, uuid::Uuid) {
    let t = issuing_core();
    let mut ci = common::customer_input("ACME GmbH");
    ci.email = "einkauf@acme.de".into();
    let c = t.core.customers().create(ci).unwrap().id;
    let inv = t.core.invoices().create_draft(c, d(2026, 12, 1)).unwrap();
    let mut input = common::draft_input(
        &inv,
        vec![line("Entwicklung", dec!(1), dec!(1000), dec!(19))],
    );
    input.invoice_date = d(2026, 12, 1);
    input.payment_days = 14;
    t.core.invoices().update_draft(inv.id, input).unwrap();
    (t, inv.id)
}

#[test]
fn settings_default_to_none_and_roundtrip_per_machine() {
    let t = common::core();
    assert_eq!(t.core.mail().settings().unwrap(), MailSettings::default());
    t.core
        .mail()
        .set_settings(MailSettings {
            client: Some("apple-mail".into()),
            account: Some("  ich@example.de ".into()),
            offer_account: Some(" angebot@example.de ".into()),
        })
        .unwrap();
    let s = t.core.mail().settings().unwrap();
    assert_eq!(s.client.as_deref(), Some("apple-mail"));
    assert_eq!(s.account.as_deref(), Some("ich@example.de"));
    assert_eq!(s.offer_account.as_deref(), Some("angebot@example.de"));
    t.core
        .mail()
        .set_settings(MailSettings {
            client: None,
            account: Some("x".into()),
            offer_account: Some("y".into()),
        })
        .unwrap();
    assert_eq!(t.core.mail().settings().unwrap(), MailSettings::default());
}

#[test]
fn template_has_german_defaults_and_is_saved_with_settings() {
    let t = common::core();
    let s = t.core.settings().get().unwrap();
    assert!(s.invoice_mail_subject.contains("{Nummer}"));
    assert!(s.invoice_mail_body.contains("{Betrag}"));
}

#[test]
fn prepare_requires_issued_invoice() {
    let (t, id) = setup();
    let r = t.core.mail().prepare_invoice(id);
    assert!(matches!(r, Err(CoreError::Validation(_))), "{r:?}");
}

#[test]
fn compose_renders_template_and_hands_over_pdf() {
    let (t, id) = setup();
    let mut s = t.core.settings().get().unwrap();
    s.invoice_mail_subject = "Rechnung {Nummer} von {Firma}".into();
    s.invoice_mail_body = "{Kunde}: {Betrag}, fällig {Faellig}, vom {Datum}".into();
    t.core.settings().save(s).unwrap();
    t.core.invoices().issue(id, d(2026, 12, 1)).unwrap();
    t.core
        .mail()
        .set_settings(MailSettings {
            client: Some("memory".into()),
            account: Some("ich@example.de".into()),
            offer_account: Some("angebot@example.de".into()),
        })
        .unwrap();
    let mail = MemoryMail::new("memory", vec![]);
    t.core.mail().compose_invoice(id, &mail).unwrap();
    let sent = mail.drafts();
    assert_eq!(sent.len(), 1);
    let d0 = &sent[0];
    assert_eq!(d0.to, vec!["einkauf@acme.de".to_string()]);
    assert_eq!(d0.subject, "Rechnung 2026-0001 von Julian Köhn Software");
    assert_eq!(
        d0.body,
        "ACME GmbH: 1.190,00 €, fällig 15.12.2026, vom 01.12.2026"
    );
    assert_eq!(d0.account.as_deref(), Some("ich@example.de"));
    assert!(d0.attachment.starts_with(t.dir.path()));
    assert!(d0.attachment.exists());
    assert!(d0.attachment.to_string_lossy().ends_with(".pdf"));
}

#[test]
fn compose_without_customer_email_leaves_recipient_empty() {
    let t = issuing_core();
    let c = t
        .core
        .customers()
        .create(common::customer_input("Ohne Mail"))
        .unwrap()
        .id;
    let inv = t.core.invoices().create_draft(c, d(2026, 12, 1)).unwrap();
    let mut input = common::draft_input(&inv, vec![line("A", dec!(1), dec!(10), dec!(19))]);
    input.invoice_date = d(2026, 12, 1);
    t.core.invoices().update_draft(inv.id, input).unwrap();
    t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap();
    let draft = t.core.mail().prepare_invoice(inv.id).unwrap();
    assert!(draft.to.is_empty());
}

// --- Angebote ---

fn open_offer(t: &common::TestCore, email: &str) -> uuid::Uuid {
    let mut ci = common::customer_input("ACME GmbH");
    ci.email = email.into();
    let c = t.core.customers().create(ci).unwrap().id;
    let o = t.core.offers().create_draft(c, d(2026, 12, 1)).unwrap();
    let input = OfferInput {
        customer_id: c,
        project_id: None,
        offer_date: d(2026, 12, 1),
        valid_until: d(2026, 12, 31),
        title: String::new(),
        intro_text: String::new(),
        closing_text: String::new(),
        lines: vec![OfferLineInput {
            kind: OfferLineKind::Item,
            article_id: None,
            title: "Entwicklung".into(),
            description: String::new(),
            quantity: dec!(1),
            unit_code: "HUR".into(),
            unit_price: dec!(1000),
            tax_rate: dec!(19),
            optional: false,
        }],
        payment_plan: Vec::new(),
        expected_updated_at: None,
        attention_id: None,
        custom: None,
    };
    t.core.offers().update_draft(o.id, input).unwrap();
    o.id
}

#[test]
fn offer_template_has_german_defaults() {
    let t = common::core();
    let s = t.core.settings().get().unwrap();
    assert_eq!(s.offer_mail_subject, "Angebot {Nummer}");
    assert!(s.offer_mail_body.contains("{Gueltig}"));
}

#[test]
fn prepare_offer_rejects_draft() {
    let t = issuing_core();
    let id = open_offer(&t, "einkauf@acme.de");
    let r = t.core.mail().prepare_offer(id);
    assert!(matches!(r, Err(CoreError::Validation(_))), "{r:?}");
}

#[test]
fn compose_offer_renders_template_and_writes_pdf() {
    let t = issuing_core();
    let id = open_offer(&t, "einkauf@acme.de");
    let mut s = t.core.settings().get().unwrap();
    s.offer_mail_subject = "Angebot {Nummer} von {Firma}".into();
    s.offer_mail_body = "{Kunde}: {Betrag}, gültig bis {Gueltig}, vom {Datum}".into();
    t.core.settings().save(s).unwrap();
    let number = t
        .core
        .offers()
        .finalize(id, d(2026, 12, 1))
        .unwrap()
        .number
        .unwrap();
    let mail = MemoryMail::new("memory", vec![]);
    t.core.mail().compose_offer(id, &mail).unwrap();
    let sent = mail.drafts();
    assert_eq!(sent.len(), 1);
    let d0 = &sent[0];
    assert_eq!(d0.to, vec!["einkauf@acme.de".to_string()]);
    assert_eq!(
        d0.subject,
        format!("Angebot {number} von Julian Köhn Software")
    );
    assert_eq!(
        d0.body,
        "ACME GmbH: 1.190,00 €, gültig bis 31.12.2026, vom 01.12.2026"
    );
    assert!(d0.attachment.starts_with(t.dir.path()));
    assert!(d0.attachment.ends_with(format!("Angebot-{number}.pdf")));
    assert!(std::fs::read(&d0.attachment).unwrap().starts_with(b"%PDF"));
}

#[test]
fn parses_osascript_lists() {
    use billings_core::mail::commands::parse_applescript_list;
    assert_eq!(
        parse_applescript_list("a@x.de, b@y.de, a@x.de,\n"),
        vec!["a@x.de", "b@y.de"]
    );
    assert!(parse_applescript_list("  \n").is_empty());
}

#[test]
fn offers_use_their_own_account_or_fall_back_to_the_invoice_account() {
    let t = issuing_core();
    let id = open_offer(&t, "einkauf@acme.de");
    t.core.offers().finalize(id, d(2026, 12, 1)).unwrap();
    let choose = |offer_account: Option<&str>| {
        t.core
            .mail()
            .set_settings(MailSettings {
                client: Some("memory".into()),
                account: Some("rechnung@example.de".into()),
                offer_account: offer_account.map(Into::into),
            })
            .unwrap();
        t.core.mail().prepare_offer(id).unwrap().account
    };
    assert_eq!(
        choose(Some("angebot@example.de")).as_deref(),
        Some("angebot@example.de")
    );
    assert_eq!(choose(None).as_deref(), Some("rechnung@example.de"));
}
