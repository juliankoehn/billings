mod common;

use billings_core::error::{CoreError, Result};
use billings_core::model::activity::ActivityInput;
use billings_core::model::article::ArticleInput;
use billings_core::model::custom::CustomModel;
use billings_core::model::customer::{CustomerInput, CustomerKind};
use billings_core::model::project::ProjectInput;
use billings_core::services::system_fields::{system_fields, system_fields_json};
use common::offer_setup::{item, offer_input};
use rust_decimal_macros::dec;
use std::path::PathBuf;
use uuid::Uuid;

/// Felder, an denen die Validierung beim Speichern hängt: leer, Ok oder Panik bei anderen Fehlern.
fn issue_keys<T>(r: Result<T>) -> Vec<String> {
    match r {
        Ok(_) => Vec::new(),
        Err(CoreError::Validation(v)) => v.into_iter().map(|i| i.field).collect(),
        Err(e) => panic!("keine Validierung: {e:?}"),
    }
}

/// Leert jedes prüfbare Feld einzeln und vergleicht mit dem Pflicht-Kennzeichen der Metadaten.
/// Felder, deren Typ nie leer sein kann (Datum, Auswahl mit Vorgabe, Zahl), dürfen nicht als
/// Pflicht gelten, weil die Validierung sie nicht prüft.
fn check(model: CustomModel, blankable: &[&str], save: impl Fn(Option<&str>) -> Vec<String>) {
    assert_eq!(
        save(None),
        Vec::<String>::new(),
        "{model:?}: Ausgangseingabe ungültig"
    );
    let fields = system_fields(model);
    for key in blankable {
        assert!(
            fields.iter().any(|f| f.key == *key),
            "{model:?}.{key} ist kein Systemfeld"
        );
    }
    for f in &fields {
        if !blankable.contains(&f.key.as_str()) {
            assert!(
                !f.required,
                "{model:?}.{} ist als Pflicht markiert, lässt sich aber nicht leer prüfen",
                f.key
            );
            continue;
        }
        let issues = save(Some(&f.key));
        assert_eq!(
            issues.contains(&f.key),
            f.required,
            "{model:?}.{}: Pflicht = {}, Meldungen beim Leeren: {issues:?}",
            f.key,
            f.required
        );
        if f.required {
            assert!(
                f.hint.is_none(),
                "{model:?}.{}: Pflicht braucht keinen Hinweis",
                f.key
            );
        }
    }
}

fn blank_customer(i: &mut CustomerInput, key: &str) {
    let s = match key {
        "companyName" => &mut i.company_name,
        "customerNumber" => &mut i.customer_number,
        "street" => &mut i.street,
        "postalCode" => &mut i.postal_code,
        "city" => &mut i.city,
        "country" => &mut i.country,
        "email" => &mut i.email,
        "phone" => &mut i.phone,
        "mobile" => &mut i.mobile,
        "vatId" => &mut i.vat_id,
        "leitwegId" => &mut i.leitweg_id,
        "firstName" => &mut i.first_name,
        "lastName" => &mut i.last_name,
        "position" => &mut i.position,
        "companyId" => {
            i.company_id = None;
            return;
        }
        "paymentDays" => {
            i.payment_days = None;
            return;
        }
        other => panic!("{other} nicht leerbar"),
    };
    s.clear();
}

const CUSTOMER_TEXT: [&str; 10] = [
    "customerNumber",
    "street",
    "postalCode",
    "city",
    "country",
    "email",
    "phone",
    "vatId",
    "leitwegId",
    "paymentDays",
];

#[test]
fn required_system_fields_match_validation() {
    let t = common::core();
    let core = &t.core;
    let full_company = || CustomerInput {
        customer_number: "K-1".into(),
        email: "a@example.org".into(),
        phone: "0221 1".into(),
        vat_id: "DE123456789".into(),
        leitweg_id: "04011000-1234512345-06".into(),
        payment_days: Some(14),
        ..common::customer_input("ACME GmbH")
    };
    let acme = core.customers().create(full_company()).unwrap();

    let mut company_keys = vec!["companyName"];
    company_keys.extend(CUSTOMER_TEXT);
    check(CustomModel::Company, &company_keys, |key| {
        let mut i = full_company();
        if let Some(k) = key {
            blank_customer(&mut i, k);
        }
        issue_keys(core.customers().create(i))
    });

    let full_person = || CustomerInput {
        kind: CustomerKind::Person,
        company_name: String::new(),
        first_name: "Erika".into(),
        last_name: "Muster".into(),
        position: "Chefin".into(),
        mobile: "0170 1".into(),
        company_id: Some(acme.id),
        ..full_company()
    };
    let mut person_keys = vec!["firstName", "lastName", "companyId", "position", "mobile"];
    // Privatpersonen haben keine USt-IdNr. und keine Leitweg-ID.
    person_keys.extend(
        CUSTOMER_TEXT
            .iter()
            .filter(|k| !matches!(**k, "vatId" | "leitwegId")),
    );
    check(CustomModel::Person, &person_keys, |key| {
        let mut i = full_person();
        if let Some(k) = key {
            blank_customer(&mut i, k);
        }
        issue_keys(core.customers().create(i))
    });

    let call = core
        .activity_types()
        .list()
        .unwrap()
        .into_iter()
        .find(|t| t.system_key.as_deref() == Some("call"))
        .unwrap()
        .id;
    check(
        CustomModel::Activity,
        &[
            "typeId",
            "subject",
            "description",
            "dueDate",
            "dueTime",
            "durationMinutes",
            "remindOffsetMinutes",
            "links",
        ],
        |key| {
            let mut i = ActivityInput {
                type_id: Some(call),
                subject: "Anruf".into(),
                description: "Rückruf erbeten".into(),
                due_date: Some(common::d(2026, 12, 18)),
                due_time: Some("14:00".into()),
                duration_minutes: Some(30),
                remind_offset_minutes: Some(15),
                links: vec![billings_core::model::activity::ActivityLink {
                    entity: billings_core::model::activity::ActivityEntity::Customer,
                    entity_id: acme.id,
                }],
                ..Default::default()
            };
            match key {
                Some("typeId") => i.type_id = None,
                Some("subject") => i.subject.clear(),
                Some("description") => i.description.clear(),
                Some("dueDate") => i.due_date = None,
                Some("dueTime") => i.due_time = None,
                Some("durationMinutes") => i.duration_minutes = None,
                Some("remindOffsetMinutes") => i.remind_offset_minutes = None,
                Some("links") => i.links.clear(),
                _ => {}
            }
            issue_keys(core.activities().create(i))
        },
    );

    check(
        CustomModel::Article,
        &["title", "description", "unitCode"],
        |key| {
            let mut i = ArticleInput {
                title: "Beratung".into(),
                description: "Stunde".into(),
                unit_code: "HUR".into(),
                unit_price: dec!(100),
                tax_rate: dec!(19),
                custom: None,
            };
            match key {
                Some("title") => i.title.clear(),
                Some("description") => i.description.clear(),
                Some("unitCode") => i.unit_code.clear(),
                _ => {}
            }
            issue_keys(core.articles().create(i))
        },
    );

    check(
        CustomModel::Project,
        &[
            "customerId",
            "name",
            "number",
            "notes",
            "budgetAmount",
            "budgetHours",
            "startDate",
            "endDate",
            "color",
            "rates",
        ],
        |key| {
            let mut i = ProjectInput {
                customer_id: acme.id,
                name: "Relaunch".into(),
                number: "P-1".into(),
                notes: "Notiz".into(),
                budget_amount: Some(dec!(1000)),
                budget_hours: Some(dec!(10)),
                start_date: Some(common::d(2026, 1, 1)),
                end_date: Some(common::d(2026, 2, 1)),
                ..Default::default()
            };
            match key {
                Some("customerId") => i.customer_id = Uuid::nil(),
                Some("name") => i.name.clear(),
                Some("number") => i.number.clear(),
                Some("notes") => i.notes.clear(),
                Some("budgetAmount") => i.budget_amount = None,
                Some("budgetHours") => i.budget_hours = None,
                Some("startDate") => i.start_date = None,
                Some("endDate") => i.end_date = None,
                Some("color") => i.color.clear(),
                Some("rates") => i.rates.clear(),
                _ => {}
            }
            issue_keys(core.projects().create(i))
        },
    );

    let offer = core
        .offers()
        .create_draft(acme.id, common::d(2026, 12, 1))
        .unwrap();
    check(
        CustomModel::Offer,
        &[
            "customerId",
            "attentionId",
            "projectId",
            "title",
            "introText",
            "closingText",
            "lines",
            "paymentPlan",
        ],
        |key| {
            let mut i = offer_input(
                &offer,
                vec![item("Beratung", dec!(1), dec!(100), dec!(19))],
                common::offer_setup::plan(&[("Anzahlung", dec!(30))]),
            );
            i.title = "Angebot".into();
            i.intro_text = "Hallo".into();
            i.closing_text = "Gruß".into();
            match key {
                Some("customerId") => i.customer_id = Uuid::nil(),
                Some("attentionId") => i.attention_id = None,
                Some("projectId") => i.project_id = None,
                Some("title") => i.title.clear(),
                Some("introText") => i.intro_text.clear(),
                Some("closingText") => i.closing_text.clear(),
                Some("lines") => i.lines.clear(),
                Some("paymentPlan") => i.payment_plan.clear(),
                _ => {}
            }
            issue_keys(core.offers().update_draft(offer.id, i))
        },
    );

    let inv = core
        .invoices()
        .create_draft(acme.id, common::d(2026, 12, 1))
        .unwrap();
    check(
        CustomModel::Invoice,
        &[
            "customerId",
            "attentionId",
            "projectId",
            "buyerReference",
            "orderReference",
            "introText",
            "closingText",
            "lines",
            "paymentMethodIds",
        ],
        |key| {
            let mut i = common::draft_input(
                &inv,
                vec![common::line("Beratung", dec!(1), dec!(100), dec!(19))],
            );
            i.buyer_reference = "04011000-1234512345-06".into();
            i.order_reference = "B-1".into();
            i.intro_text = "Hallo".into();
            i.closing_text = "Gruß".into();
            match key {
                Some("customerId") => i.customer_id = Uuid::nil(),
                Some("attentionId") => i.attention_id = None,
                Some("projectId") => i.project_id = None,
                Some("buyerReference") => i.buyer_reference.clear(),
                Some("orderReference") => i.order_reference.clear(),
                Some("introText") => i.intro_text.clear(),
                Some("closingText") => i.closing_text.clear(),
                Some("lines") => i.lines.clear(),
                Some("paymentMethodIds") => i.payment_method_ids.clear(),
                _ => {}
            }
            issue_keys(core.invoices().update_draft(inv.id, i))
        },
    );
}

#[test]
fn conditional_system_fields_explain_when_they_are_required() {
    let hint = |m: CustomModel, key: &str| {
        system_fields(m)
            .into_iter()
            .find(|f| f.key == key)
            .unwrap_or_else(|| panic!("{m:?}.{key}"))
            .hint
    };
    assert_eq!(
        hint(CustomModel::Company, "vatId").as_deref(),
        Some("Pflicht bei Reverse Charge")
    );
    assert_eq!(
        hint(CustomModel::Person, "street").as_deref(),
        Some("Pflicht beim Versand")
    );
    assert_eq!(
        hint(CustomModel::Invoice, "lines").as_deref(),
        Some("Pflicht beim Stellen")
    );
    assert_eq!(hint(CustomModel::Company, "phone"), None);
}

/// Die UI-Fakes lesen die Systemfelder aus `systemFields.json` neben den TypeScript-Bindings.
/// Wie die Bindings schreibt dieser Test die Datei neu; ist sie veraltet, schlägt er zusätzlich
/// fehl, damit eine nicht committete Änderung im CI auffällt.
#[test]
fn system_fields_json_is_up_to_date() {
    let dir = std::env::var_os("TS_RS_EXPORT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ui/src/lib/api/generated")
        });
    let path = dir.join("systemFields.json");
    let want = system_fields_json();
    // Windows-Checkouts können die Datei mit CRLF auschecken (core.autocrlf).
    let have = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    if have != want {
        std::fs::write(&path, &want).unwrap();
        panic!(
            "{} war veraltet und wurde neu geschrieben – bitte committen",
            path.display()
        );
    }
    let parsed: serde_json::Value = serde_json::from_str(&want).unwrap();
    for m in CustomModel::ALL {
        let name = serde_json::to_value(m).unwrap();
        assert!(parsed.get(name.as_str().unwrap()).is_some(), "{m:?}");
    }
}
