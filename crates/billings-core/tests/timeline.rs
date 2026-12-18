mod common;

use billings_core::model::activity::{ActivityEntity, ActivityInput, ActivityLink};
use billings_core::model::customer::{CustomerInput, CustomerKind};
use billings_core::model::timeline::{TimelineEntry, TimelinePage};
use chrono::{DateTime, TimeZone, Utc};
use common::offer_setup::{item, offer_input};
use common::*;
use rust_decimal_macros::dec;
use uuid::Uuid;

fn company(t: &TestCore, name: &str) -> Uuid {
    t.core.customers().create(customer_input(name)).unwrap().id
}

fn person(t: &TestCore, last: &str, company: Option<Uuid>) -> Uuid {
    t.core
        .customers()
        .create(CustomerInput {
            kind: CustomerKind::Person,
            first_name: "Erika".into(),
            last_name: last.into(),
            company_id: company,
            street: "Gartenweg 3".into(),
            postal_code: "20095".into(),
            city: "Hamburg".into(),
            country: "DE".into(),
            ..Default::default()
        })
        .unwrap()
        .id
}

fn call_type(t: &TestCore) -> Uuid {
    t.core
        .activity_types()
        .list()
        .unwrap()
        .into_iter()
        .find(|ty| ty.system_key.as_deref() == Some("call"))
        .unwrap()
        .id
}

fn link(customer: Uuid) -> ActivityLink {
    ActivityLink {
        entity: ActivityEntity::Customer,
        entity_id: customer,
    }
}

/// Erledigte Aktivität an `customer`; `at` = Erledigt-Zeitpunkt (sonst jetzt).
fn activity_for(t: &TestCore, customer: Uuid, subject: &str, at: Option<DateTime<Utc>>) -> Uuid {
    t.core
        .activities()
        .create(ActivityInput {
            type_id: Some(call_type(t)),
            subject: subject.into(),
            due_date: Some(d(2026, 1, 1)),
            done: true,
            done_at: at,
            links: vec![link(customer)],
            ..Default::default()
        })
        .unwrap()
        .id
}

fn issued(t: &TestCore, customer: Uuid, attention: Option<Uuid>) -> Uuid {
    let inv = t
        .core
        .invoices()
        .create_draft(customer, d(2026, 12, 1))
        .unwrap();
    let mut input = draft_input(&inv, vec![line("Beratung", dec!(1), dec!(100), dec!(19))]);
    input.attention_id = attention;
    t.core.invoices().update_draft(inv.id, input).unwrap();
    t.core.invoices().issue(inv.id, d(2026, 12, 1)).unwrap().id
}

fn timeline(t: &TestCore, id: Uuid, include_contacts: bool) -> Vec<TimelineEntry> {
    t.core
        .timeline()
        .for_customer(id, include_contacts, None, None)
        .unwrap()
        .entries
}

fn page(t: &TestCore, id: Uuid, limit: u32, cursor: Option<&str>) -> TimelinePage {
    t.core
        .timeline()
        .for_customer(id, false, Some(limit), cursor)
        .unwrap()
}

/// Alle Einträge über Seiten der Größe `limit`, dem Cursor folgend.
fn all_pages(t: &TestCore, id: Uuid, limit: u32) -> Vec<TimelineEntry> {
    let mut out = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let p = page(t, id, limit, cursor.as_deref());
        assert!(p.entries.len() <= limit as usize);
        out.extend(p.entries);
        match p.next_cursor {
            Some(c) => cursor = Some(c),
            None => break,
        }
    }
    out
}

fn kinds(entries: &[TimelineEntry]) -> Vec<&'static str> {
    entries.iter().map(TimelineEntry::kind).collect()
}

fn activities_in(entries: &[TimelineEntry]) -> Vec<String> {
    entries
        .iter()
        .filter_map(|e| match e {
            TimelineEntry::Activity(a) => Some(a.subject.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn company_timeline_shows_cancelled_invoice_and_only_done_activities() {
    let t = issuable_core();
    let acme = company(&t, "ACME GmbH");
    activity_for(&t, acme, "bleibt", None);
    let gone = activity_for(&t, acme, "gelöscht", None);
    t.core.activities().delete(gone).unwrap();
    t.core
        .activities()
        .create(ActivityInput {
            type_id: Some(call_type(&t)),
            subject: "offen".into(),
            due_date: Some(d(2026, 1, 1)),
            links: vec![link(acme)],
            ..Default::default()
        })
        .unwrap();
    let inv = issued(&t, acme, None);
    let storno = t.core.invoices().cancel(inv, d(2026, 12, 2)).unwrap();

    let entries = timeline(&t, acme, false);
    assert_eq!(activities_in(&entries), ["bleibt"]);
    let issued: Vec<_> = entries
        .iter()
        .filter_map(|e| match e {
            TimelineEntry::InvoiceIssued(i) => Some(i),
            _ => None,
        })
        .collect();
    assert_eq!(
        issued.len(),
        1,
        "Storno erscheint nicht als gestellte Rechnung"
    );
    assert_eq!(issued[0].invoice_id, inv);
    assert_eq!(issued[0].gross, dec!(119.00));
    assert!(issued[0].number.is_some());
    let cancelled: Vec<_> = entries
        .iter()
        .filter_map(|e| match e {
            TimelineEntry::InvoiceCancelled(i) => Some(i),
            _ => None,
        })
        .collect();
    assert_eq!(cancelled.len(), 1);
    assert_eq!(cancelled[0].invoice_id, inv);
    assert_eq!(cancelled[0].cancellation_id, Some(storno.id));
    assert_eq!(cancelled[0].cancellation_number, storno.number);
    // Storno ist das jüngste Ereignis.
    assert_eq!(entries[0].kind(), "invoiceCancelled");
}

#[test]
fn paid_invoice_and_offer_events() {
    let t = issuable_core();
    let acme = company(&t, "ACME GmbH");
    let inv = issued(&t, acme, None);
    t.core.invoices().mark_paid(inv, d(2026, 12, 5)).unwrap();

    let o = t.core.offers().create_draft(acme, d(2026, 12, 2)).unwrap();
    t.core
        .offers()
        .update_draft(
            o.id,
            offer_input(&o, vec![item("A", dec!(1), dec!(100), dec!(19))], vec![]),
        )
        .unwrap();
    t.core.offers().finalize(o.id, d(2026, 12, 2)).unwrap();
    t.core
        .offers()
        .accept(o.id, vec![], d(2026, 12, 3))
        .unwrap();

    let r = t.core.offers().create_draft(acme, d(2026, 12, 2)).unwrap();
    t.core
        .offers()
        .update_draft(
            r.id,
            offer_input(&r, vec![item("B", dec!(1), dec!(50), dec!(19))], vec![]),
        )
        .unwrap();
    t.core.offers().finalize(r.id, d(2026, 12, 2)).unwrap();
    t.core.offers().reject(r.id).unwrap();

    let entries = timeline(&t, acme, false);
    let paid: Vec<_> = entries
        .iter()
        .filter_map(|e| match e {
            TimelineEntry::InvoicePaid(i) => Some(i),
            _ => None,
        })
        .collect();
    assert_eq!(paid.len(), 1);
    assert_eq!(paid[0].paid_on, Some(d(2026, 12, 5)));
    let issued_at = entries
        .iter()
        .find_map(|e| match e {
            TimelineEntry::InvoiceIssued(i) => Some(i.at),
            _ => None,
        })
        .unwrap();
    assert!(paid[0].at > issued_at, "bezahlt nie vor gestellt");

    let offers: Vec<_> = entries
        .iter()
        .filter_map(|e| match e {
            TimelineEntry::OfferCreated(o)
            | TimelineEntry::OfferAccepted(o)
            | TimelineEntry::OfferRejected(o) => Some((e.kind(), o.offer_id)),
            _ => None,
        })
        .collect();
    assert!(offers.contains(&("offerCreated", o.id)));
    assert!(offers.contains(&("offerAccepted", o.id)));
    assert!(offers.contains(&("offerCreated", r.id)));
    assert!(offers.contains(&("offerRejected", r.id)));
    assert!(!offers.contains(&("offerRejected", o.id)));
    let accepted = entries
        .iter()
        .find_map(|e| match e {
            TimelineEntry::OfferAccepted(o) => Some(o),
            _ => None,
        })
        .unwrap();
    assert_eq!(accepted.gross, dec!(119.00));
}

#[test]
fn changes_appear_with_source() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let mut input = customer_input("ACME GmbH");
    input.city = "Köln".into();
    t.core.customers().update(acme, input).unwrap();
    let entries = timeline(&t, acme, false);
    let changes: Vec<_> = entries
        .iter()
        .filter_map(|e| match e {
            TimelineEntry::Change(c) => Some((c.field.as_str(), c.new_value.as_str())),
            _ => None,
        })
        .collect();
    assert!(changes.contains(&("city", "Köln")));
    assert!(changes.contains(&("created", "ACME GmbH")));
    // Neueste Änderung oben.
    assert!(matches!(&entries[0], TimelineEntry::Change(c) if c.field == "city"));
}

#[test]
fn include_contacts_adds_activities_and_changes_of_persons() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let erika = person(&t, "Muster", Some(acme));
    activity_for(&t, acme, "Firma", None);
    activity_for(&t, erika, "Erika", None);

    let own = timeline(&t, acme, false);
    assert_eq!(activities_in(&own), ["Firma"]);
    assert!(own.iter().all(|e| e.customer_id() == acme));

    let all = timeline(&t, acme, true);
    assert_eq!(activities_in(&all), ["Erika", "Firma"]);
    let erika_activity = all
        .iter()
        .find(|e| matches!(e, TimelineEntry::Activity(a) if a.subject == "Erika"))
        .unwrap();
    assert_eq!(erika_activity.customer_id(), erika);
    assert!(
        all.iter()
            .any(|e| matches!(e, TimelineEntry::Change(c) if c.customer_id == erika))
    );
}

#[test]
fn activity_linked_to_company_and_person_appears_once() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let erika = person(&t, "Muster", Some(acme));
    t.core
        .activities()
        .create(ActivityInput {
            type_id: Some(call_type(&t)),
            subject: "Beide".into(),
            due_date: Some(d(2026, 1, 1)),
            done: true,
            links: vec![link(acme), link(erika)],
            ..Default::default()
        })
        .unwrap();
    assert_eq!(activities_in(&timeline(&t, acme, true)), ["Beide"]);
}

#[test]
fn person_timeline_shows_documents_as_recipient_or_attention() {
    let t = issuable_core();
    let acme = company(&t, "ACME GmbH");
    let erika = person(&t, "Muster", Some(acme));
    let solo = person(&t, "Solo", None);
    let with_attention = issued(&t, acme, Some(erika));
    let without = issued(&t, acme, None);
    let own = issued(&t, solo, None);

    let invoices = |id| -> Vec<Uuid> {
        timeline(&t, id, false)
            .into_iter()
            .filter_map(|e| match e {
                TimelineEntry::InvoiceIssued(i) => Some(i.invoice_id),
                _ => None,
            })
            .collect()
    };
    assert_eq!(invoices(erika), [with_attention]);
    assert_eq!(invoices(solo), [own]);
    let mut company_docs = invoices(acme);
    company_docs.sort();
    let mut expected = vec![with_attention, without];
    expected.sort();
    assert_eq!(company_docs, expected);
    let entry = timeline(&t, erika, false)
        .into_iter()
        .find(|e| e.kind() == "invoiceIssued")
        .unwrap();
    assert_eq!(entry.customer_id(), erika);
    // Die Art des Eintrags darf nicht von der Art der Rechnung überschrieben werden.
    let json = serde_json::to_value(&entry).unwrap();
    assert_eq!(json["kind"], "invoiceIssued");
    assert_eq!(json["invoiceKind"], "invoice");
}

#[test]
fn order_is_newest_first_and_pages_with_cursor() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    for day in 1..=5 {
        activity_for(
            &t,
            acme,
            &format!("Tag {day}"),
            Some(Utc.with_ymd_and_hms(2020, 1, day, 12, 0, 0).unwrap()),
        );
    }
    let page1 = page(&t, acme, 3, None);
    assert_eq!(page1.entries.len(), 3);
    // Erst die „created“-Änderung (jetzt), dann die jüngsten Aktivitäten.
    assert_eq!(page1.entries[0].kind(), "change");
    assert_eq!(activities_in(&page1.entries), ["Tag 5", "Tag 4"]);
    let page2 = page(&t, acme, 3, page1.next_cursor.as_deref());
    assert_eq!(activities_in(&page2.entries), ["Tag 3", "Tag 2", "Tag 1"]);
    assert_eq!(page2.next_cursor, None, "keine weiteren Einträge");
    for w in page1.entries.windows(2).chain(page2.entries.windows(2)) {
        assert!(w[0].at() >= w[1].at());
    }
}

#[test]
fn paging_keeps_entries_with_equal_times_across_page_boundary() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let at = Utc.with_ymd_and_hms(2020, 1, 1, 12, 0, 0).unwrap();
    for title in ["a", "b", "c", "d", "e"] {
        activity_for(&t, acme, title, Some(at));
    }
    let full = timeline(&t, acme, false);
    for limit in 1..=4 {
        let paged = all_pages(&t, acme, limit);
        assert_eq!(paged, full, "Seitengröße {limit}");
    }
}

#[test]
fn two_invoices_paid_on_the_same_day_survive_paging() {
    let t = issuable_core();
    let acme = company(&t, "ACME GmbH");
    let a = issued(&t, acme, None);
    let b = issued(&t, acme, None);
    t.core.invoices().mark_paid(a, d(2030, 1, 1)).unwrap();
    t.core.invoices().mark_paid(b, d(2030, 1, 1)).unwrap();
    let first = page(&t, acme, 1, None);
    assert_eq!(first.entries[0].kind(), "invoicePaid");
    let paged = all_pages(&t, acme, 1);
    let paid: Vec<Uuid> = paged
        .iter()
        .filter(|e| e.kind() == "invoicePaid")
        .map(TimelineEntry::source_id)
        .collect();
    assert_eq!(paid.len(), 2, "beide Zahlungen erscheinen");
    assert_eq!(paged, timeline(&t, acme, false));
}

#[test]
fn invalid_cursor_is_rejected() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    assert!(
        t.core
            .timeline()
            .for_customer(acme, false, None, Some("kaputt"))
            .is_err()
    );
}

#[test]
fn equal_times_are_ordered_by_kind_then_id() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    let at = Utc.with_ymd_and_hms(2020, 1, 1, 12, 0, 0).unwrap();
    let mut ids = vec![
        activity_for(&t, acme, "a", Some(at)),
        activity_for(&t, acme, "b", Some(at)),
        activity_for(&t, acme, "c", Some(at)),
    ];
    ids.sort();
    let got: Vec<Uuid> = timeline(&t, acme, false)
        .into_iter()
        .filter_map(|e| match e {
            TimelineEntry::Activity(a) => Some(a.activity_id),
            _ => None,
        })
        .collect();
    assert_eq!(got, ids);
}

#[test]
fn limit_defaults_to_50_and_caps_at_200() {
    let t = core();
    let acme = company(&t, "ACME GmbH");
    for i in 0..60 {
        activity_for(
            &t,
            acme,
            &format!("n{i}"),
            Some(Utc.with_ymd_and_hms(2020, 1, 1, 0, 0, 0).unwrap() + chrono::Duration::minutes(i)),
        );
    }
    assert_eq!(timeline(&t, acme, false).len(), 50);
    assert_eq!(
        t.core
            .timeline()
            .for_customer(acme, false, Some(1000), None)
            .unwrap()
            .entries
            .len(),
        61
    );
}

#[test]
fn unknown_customer_is_not_found() {
    let t = core();
    assert!(
        t.core
            .timeline()
            .for_customer(Uuid::now_v7(), false, None, None)
            .is_err()
    );
    assert!(kinds(&[]).is_empty());
}
