use billings_core::Core;
use billings_core::model::customer::{CustomerKind, split_name};
use rusqlite::{Connection, OptionalExtension, params};

const ACME: &str = "00000000-0000-7000-8000-000000000001";
const ERIKA: &str = "00000000-0000-7000-8000-000000000002";
const SOLO: &str = "00000000-0000-7000-8000-000000000003";
const BETA: &str = "00000000-0000-7000-8000-000000000004";
const GONE: &str = "00000000-0000-7000-8000-000000000005";
const T: &str = "2026-01-01T00:00:00Z";
const SNAPSHOT: &str = r#"{"buyer":{"companyName":"ACME","contactName":"Max Mustermann"},  "x":1}"#;

fn customer(conn: &Connection, id: &str, number: &str, company: &str, contact: &str) {
    conn.execute(
        "INSERT INTO customers (id, customer_number, company_name, contact_name, street, postal_code, city,
           country, email, tax_mode, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, 'Weg 1', '10115', 'Berlin', 'DE', ?5, 'domestic', ?6, ?6)",
        params![id, number, company, contact, format!("{number}@example.org"), T],
    )
    .unwrap();
}

fn invoice(conn: &Connection, id: &str, customer: &str, status: &str, snapshot: Option<&str>) {
    conn.execute(
        "INSERT INTO invoices (id, status, kind, customer_id, invoice_date, service_time, payment_days,
           snapshot, created_at, updated_at)
         VALUES (?1, ?2, 'invoice', ?3, '2026-01-01', '{}', 14, ?4, ?5, ?5)",
        params![id, status, customer, snapshot, T],
    )
    .unwrap();
}

fn offer(conn: &Connection, id: &str, customer: &str, status: &str, snapshot: Option<&str>) {
    conn.execute(
        "INSERT INTO offers (id, status, customer_id, offer_date, valid_until, snapshot, created_at, updated_at)
         VALUES (?1, ?2, ?3, '2026-01-01', '2026-02-01', ?4, ?5, ?5)",
        params![id, status, customer, snapshot, T],
    )
    .unwrap();
}

fn link(conn: &Connection, customer: &str, external: &str, contact_name: &str) {
    let base = serde_json::json!({
        "companyName": "X", "contactName": contact_name, "street": "", "postalCode": "",
        "city": "", "country": "", "email": ""
    });
    conn.execute(
        "INSERT INTO contact_links (customer_id, machine_id, source, external_id, base, linked_at, checked_at)
         VALUES (?1, 'm', 'memory', ?2, ?3, ?4, ?4)",
        params![customer, external, base.to_string(), T],
    )
    .unwrap();
}

fn custom_field(conn: &Connection, id: &str, column: &str, key: &str, position: i64) {
    conn.execute_batch(&format!(
        "ALTER TABLE customers_x ADD COLUMN \"{column}\" TEXT"
    ))
    .unwrap();
    conn.execute(
        "INSERT INTO custom_fields (id, model, column_name, key, label, field_type, position, created_at, updated_at)
         VALUES (?1, 'customer', ?2, ?3, ?3, 'text', ?4, ?5, ?5)",
        params![id, column, key, position, T],
    )
    .unwrap();
}

/// Datenbank auf Stand 10 mit Altdaten; danach Migration 011.
fn migrated() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = Connection::open(dir.path().join("billings.sqlite3")).unwrap();
    billings_core::db::configure(&conn).unwrap();
    billings_core::db::migrate_to(&mut conn, 10).unwrap();

    customer(&conn, ACME, "K-1", "ACME", "Max Mustermann");
    customer(&conn, ERIKA, "K-2", "", "  Erika   Muster ");
    customer(&conn, SOLO, "K-3", "Solo GmbH", "");
    customer(&conn, BETA, "K-4", "Beta GmbH", "Bernd Beta");
    customer(&conn, GONE, "K-5", "Alt AG", "Otto Alt");
    conn.execute(
        "UPDATE customers SET deleted_at = ?2 WHERE id = ?1",
        params![GONE, T],
    )
    .unwrap();

    invoice(&conn, "inv-draft", ACME, "draft", None);
    invoice(&conn, "inv-issued", ACME, "issued", Some(SNAPSHOT));
    invoice(&conn, "inv-paid", ACME, "paid", Some(SNAPSHOT));
    invoice(&conn, "inv-erika", ERIKA, "draft", None);
    offer(&conn, "off-draft", ACME, "draft", None);
    offer(&conn, "off-open", ACME, "open", None);
    offer(&conn, "off-accepted", ACME, "accepted", Some(SNAPSHOT));
    // Abgelehnte Angebote haben keinen Snapshot und rendern live.
    offer(&conn, "off-rejected", ACME, "rejected", None);

    link(&conn, ACME, "card-acme", "Max Mustermann");
    link(&conn, BETA, "card-beta", "");
    link(&conn, ERIKA, "card-erika", "Erika Muster");

    custom_field(&conn, "cf-person", "f_person", "hobby", 1);
    custom_field(&conn, "cf-company", "f_company", "branche", 2);
    custom_field(&conn, "cf-empty", "f_empty", "leer", 3);
    conn.execute(
        "INSERT INTO customers_x (customer_id, f_person, f_company, f_empty) VALUES (?1, 'Segeln', NULL, '')",
        [ERIKA],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO customers_x (customer_id, f_person, f_company) VALUES (?1, 'Golf', 'Handel')",
        [ACME],
    )
    .unwrap();
    // Ein Feld eines anderen Modells bleibt unberührt.
    conn.execute(
        "INSERT INTO custom_fields (id, model, column_name, key, label, field_type, position, created_at, updated_at)
         VALUES ('cf-article', 'article', 'f_art', 'art', 'art', 'text', 1, ?1, ?1)",
        [T],
    )
    .unwrap();

    // Nur bis 011: Migration 012 trennt die „beide“-Felder (eigener Test).
    billings_core::db::migrate_to(&mut conn, 11).unwrap();
    (dir, conn)
}

fn person_of(conn: &Connection, company: &str) -> Option<String> {
    conn.query_row(
        "SELECT id FROM customers WHERE company_id = ?1",
        [company],
        |r| r.get(0),
    )
    .optional()
    .unwrap()
}

fn text(conn: &Connection, sql: &str, id: &str) -> Option<String> {
    conn.query_row(sql, [id], |r| r.get(0)).unwrap()
}

#[test]
fn migration_reaches_version_11() {
    let (_dir, conn) = migrated();
    let v: i64 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v, 11);
}

#[test]
fn company_with_contact_name_gets_contact_person() {
    let (dir, conn) = migrated();
    let person = person_of(&conn, ACME).expect("Ansprechpartner angelegt");
    drop(conn);
    let core = Core::open(dir.path()).unwrap();
    let c = core.customers();
    let acme = c.get(ACME.parse().unwrap()).unwrap();
    assert_eq!(acme.kind, CustomerKind::Company);
    assert_eq!(acme.contact_name, "");
    assert_eq!(acme.customer_number, "K-1");
    let p = c.get(person.parse().unwrap()).unwrap();
    assert_eq!(p.kind, CustomerKind::Person);
    assert_eq!(p.first_name, "Max");
    assert_eq!(p.last_name, "Mustermann");
    assert_eq!(p.contact_name, "Max Mustermann");
    assert_eq!(p.company_id, Some(acme.id));
    assert_eq!(p.email, acme.email);
    assert_eq!(p.customer_number, "");
    assert_eq!(p.street, "");
    assert_eq!(c.contacts_of(acme.id).unwrap(), vec![p]);
    // Firma ohne Ansprechpartner bekommt keine Person.
    assert_eq!(c.contacts_of(SOLO.parse().unwrap()).unwrap(), vec![]);
}

#[test]
fn company_without_name_becomes_person() {
    let (dir, conn) = migrated();
    drop(conn);
    let core = Core::open(dir.path()).unwrap();
    let erika = core.customers().get(ERIKA.parse().unwrap()).unwrap();
    assert_eq!(erika.kind, CustomerKind::Person);
    assert_eq!(erika.company_id, None);
    assert_eq!(erika.first_name, "Erika");
    assert_eq!(erika.last_name, "Muster");
    assert_eq!(erika.contact_name, "Erika Muster");
    assert_eq!(erika.customer_number, "K-2");
    assert!(erika.is_billable());
}

#[test]
fn deleted_company_gets_deleted_contact_person() {
    let (_dir, conn) = migrated();
    let person = person_of(&conn, GONE).expect("Person angelegt");
    let deleted = text(
        &conn,
        "SELECT deleted_at FROM customers WHERE id = ?1",
        &person,
    );
    assert_eq!(deleted.as_deref(), Some(T));
}

#[test]
fn open_documents_get_attention_issued_ones_do_not() {
    let (_dir, conn) = migrated();
    let person = person_of(&conn, ACME).unwrap();
    let att = |table: &str, id: &str| {
        text(
            &conn,
            &format!("SELECT attention_id FROM {table} WHERE id = ?1"),
            id,
        )
    };
    assert_eq!(att("invoices", "inv-draft"), Some(person.clone()));
    assert_eq!(att("invoices", "inv-issued"), None);
    assert_eq!(att("invoices", "inv-paid"), None);
    assert_eq!(att("invoices", "inv-erika"), None);
    assert_eq!(att("offers", "off-draft"), Some(person.clone()));
    assert_eq!(att("offers", "off-open"), Some(person.clone()));
    assert_eq!(att("offers", "off-accepted"), None);
    assert_eq!(att("offers", "off-rejected"), Some(person));
    for id in ["inv-issued", "inv-paid"] {
        assert_eq!(
            text(&conn, "SELECT snapshot FROM invoices WHERE id = ?1", id).as_deref(),
            Some(SNAPSHOT),
            "Snapshot byte-gleich"
        );
    }
    // Empfänger bleiben.
    assert_eq!(
        text(
            &conn,
            "SELECT customer_id FROM invoices WHERE id = ?1",
            "inv-issued"
        )
        .as_deref(),
        Some(ACME)
    );
}

#[test]
fn contact_links_follow_the_person_card() {
    let (_dir, conn) = migrated();
    let linked = |external: &str| {
        text(
            &conn,
            "SELECT customer_id FROM contact_links WHERE external_id = ?1",
            external,
        )
    };
    assert_eq!(linked("card-acme"), person_of(&conn, ACME));
    assert_eq!(linked("card-beta").as_deref(), Some(BETA));
    assert_eq!(linked("card-erika").as_deref(), Some(ERIKA));
}

#[test]
fn custom_fields_apply_to_companies_unless_private_customer_has_value() {
    let (_dir, conn) = migrated();
    let applies = |id: &str| {
        text(
            &conn,
            "SELECT applies_to FROM custom_fields WHERE id = ?1",
            id,
        )
    };
    assert_eq!(applies("cf-person").as_deref(), Some("both"));
    assert_eq!(applies("cf-company").as_deref(), Some("company"));
    assert_eq!(applies("cf-empty").as_deref(), Some("company"));
    assert_eq!(applies("cf-article").as_deref(), Some("both"));
    // Werte bleiben erhalten, neue Personen bekommen keine Begleitzeile.
    assert_eq!(
        text(
            &conn,
            "SELECT f_person FROM customers_x WHERE customer_id = ?1",
            ERIKA
        )
        .as_deref(),
        Some("Segeln")
    );
    let person = person_of(&conn, ACME).unwrap();
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM customers_x WHERE customer_id = ?1",
            [&person],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 0);
}

#[test]
fn messy_private_names_survive_migration() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = Connection::open(dir.path().join("billings.sqlite3")).unwrap();
    billings_core::db::configure(&conn).unwrap();
    billings_core::db::migrate_to(&mut conn, 10).unwrap();
    let cases = [
        (
            "00000000-0000-7000-8000-0000000000a1",
            "Dr. Max von Müller",
            "Dr. Max von",
            "Müller",
            "Dr. Max von Müller",
        ),
        (
            "00000000-0000-7000-8000-0000000000a2",
            "Müller",
            "",
            "Müller",
            "Müller",
        ),
        ("00000000-0000-7000-8000-0000000000a3", "", "", "", ""),
        (
            "00000000-0000-7000-8000-0000000000a4",
            "  Max   Mustermann ",
            "Max",
            "Mustermann",
            "Max Mustermann",
        ),
    ];
    for (id, name, ..) in cases {
        customer(&conn, id, "", "", name);
    }
    billings_core::db::migrate(&mut conn).unwrap();
    for (id, _, first, last, full) in cases {
        let row: (String, String, String, String) = conn
            .query_row(
                "SELECT kind, first_name, last_name, contact_name FROM customers WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(
            row,
            ("person".into(), first.into(), last.into(), full.into())
        );
    }
}

#[test]
fn split_name_cases() {
    let s = |n: &str| {
        let (a, b) = split_name(n);
        (a, b)
    };
    assert_eq!(
        s("Dr. Max von Müller"),
        ("Dr. Max von".into(), "Müller".into())
    );
    assert_eq!(s("Müller"), (String::new(), "Müller".into()));
    assert_eq!(
        s("  Max   Mustermann "),
        ("Max".into(), "Mustermann".into())
    );
    assert_eq!(s(""), (String::new(), String::new()));
}

#[test]
fn fresh_database_reaches_latest_version() {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::open(dir.path()).unwrap();
    let conn = Connection::open(core.db_path()).unwrap();
    let v: i64 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v, 16);
    assert_eq!(v, 15);
}
