//! Bezeichnung und Beschreibung einer Position dürfen Zeilenumbrüche enthalten.
mod common;

use billings_core::einvoice::{Profile, cii_xml};
use common::*;
use rust_decimal_macros::dec;

#[test]
fn line_breaks_reach_pdf_and_e_invoice() {
    let t = issuable_core();
    let customer = t.core.customers().create(customer_input("ACME")).unwrap();
    let mut l = line("Entwicklung\nBackend", dec!(1), dec!(100), dec!(19));
    l.description = "Zeile eins\nZeile zwei\n\nNach Leerzeile\n".into();
    let inv = draft_with(&t, customer.id, None, vec![l.clone()]);

    let pdf = t.core.invoices().preview_pdf(inv.id).unwrap();
    let text = pdf_extract::extract_text_from_mem(&pdf).unwrap();
    // Auf derselben Zeile stünde zwischen den Teilen ein Leerzeichen.
    for joined in ["Entwicklung Backend", "Zeile eins Zeile zwei", "zwei Nach"] {
        assert!(!text.contains(joined), "{joined}: {text}");
    }
    for part in [
        "Entwicklung",
        "Backend",
        "Zeile eins",
        "Zeile zwei",
        "Nach Leerzeile",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }

    let issued = t.core.invoices().issue(inv.id, d(2026, 12, 28)).unwrap();
    let snap = issued.snapshot.unwrap();
    assert_eq!(snap.lines[0].title, l.title);
    let xml = cii_xml(&snap, Profile::En16931);
    // BT-153 ist ein Name und bleibt einzeilig, BT-154 behält die Umbrüche.
    assert!(xml.contains("<ram:Name>Entwicklung Backend</ram:Name>"));
    assert!(
        xml.contains("<ram:Description>Zeile eins\nZeile zwei\n\nNach Leerzeile</ram:Description>")
    );
}
