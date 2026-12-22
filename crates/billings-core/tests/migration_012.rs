use billings_core::Core;
use billings_core::custom_text::document_values;
use billings_core::model::crm::CrmModel;
use billings_core::model::custom::{AppliesTo, CustomModel, FieldInput, FieldType, RevisionKind};
use rusqlite::{Connection, params};

const ACME: &str = "00000000-0000-7000-8000-000000000001";
const MAX: &str = "00000000-0000-7000-8000-000000000002";
const ERIKA: &str = "00000000-0000-7000-8000-000000000003";
const PAULA: &str = "00000000-0000-7000-8000-000000000004";
const BETA: &str = "00000000-0000-7000-8000-000000000005";
const BOTH: &str = "00000000-0000-7000-8000-0000000000b1";
const FIRM: &str = "00000000-0000-7000-8000-0000000000b2";
const PERS: &str = "00000000-0000-7000-8000-0000000000b3";
const T: &str = "2026-01-01T00:00:00Z";

fn company(conn: &Connection, id: &str, name: &str) {
    conn.execute(
        "INSERT INTO customers (id, customer_number, company_name, street, postal_code, city,
           country, tax_mode, created_at, updated_at, kind)
         VALUES (?1, ?1, ?2, 'Weg 1', '10115', 'Berlin', 'DE', 'domestic', ?3, ?3, 'company')",
        params![id, name, T],
    )
    .unwrap();
}

fn person(conn: &Connection, id: &str, first: &str, last: &str, company: Option<&str>) {
    conn.execute(
        "INSERT INTO customers (id, customer_number, contact_name, street, postal_code, city,
           country, tax_mode, created_at, updated_at, kind, company_id, first_name, last_name)
         VALUES (?1, '', ?2, 'Weg 2', '10115', 'Berlin', 'DE', 'domestic', ?3, ?3, 'person', ?4, ?5, ?6)",
        params![id, format!("{first} {last}"), T, company, first, last],
    )
    .unwrap();
}

fn invoice(conn: &Connection, id: &str, customer: &str, status: &str) {
    conn.execute(
        "INSERT INTO invoices (id, status, kind, customer_id, invoice_date, service_time, payment_days,
           created_at, updated_at)
         VALUES (?1, ?2, 'invoice', ?3, '2026-01-01', '{}', 14, ?4, ?4)",
        params![id, status, customer, T],
    )
    .unwrap();
}

fn field(conn: &Connection, id: &str, column: &str, key: &str, applies: &str, position: i64) {
    conn.execute_batch(&format!(
        "ALTER TABLE customers_x ADD COLUMN \"{column}\" TEXT"
    ))
    .unwrap();
    conn.execute(
        "INSERT INTO custom_fields (id, model, column_name, key, label, field_type, required, options,
           show_on_documents, position, created_at, updated_at, applies_to)
         VALUES (?1, 'customer', ?2, ?3, ?4, 'select', 1, ?5, 1, ?6, ?7, ?7, ?8)",
        params![
            id,
            column,
            key,
            format!("Feld {key}"),
            r#"[{"id":"nord","label":"Nord","hidden":false},{"id":"sued","label":"Süd","hidden":true}]"#,
            position,
            T,
            applies
        ],
    )
    .unwrap();
}

fn value(conn: &Connection, customer: &str, column: &str, v: &str) {
    conn.execute(
        "INSERT INTO customers_x (customer_id) VALUES (?1) ON CONFLICT DO NOTHING",
        [customer],
    )
    .unwrap();
    conn.execute(
        &format!("UPDATE customers_x SET \"{column}\" = ?2 WHERE customer_id = ?1"),
        params![customer, v],
    )
    .unwrap();
}

const BOTH_COL: &str = "f_000000000000700080000000000000b1";
const FIRM_COL: &str = "f_000000000000700080000000000000b2";
const PERS_COL: &str = "f_000000000000700080000000000000b3";

/// Datenbank auf Stand 11 mit Feldern für beide Arten und Werten an Firmen und Personen;
/// danach alle Migrationen.
fn migrated() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = Connection::open(dir.path().join("billings.sqlite3")).unwrap();
    billings_core::db::configure(&conn).unwrap();
    billings_core::db::migrate_to(&mut conn, 11).unwrap();

    company(&conn, ACME, "ACME");
    company(&conn, BETA, "Beta");
    person(&conn, MAX, "Max", "Muster", Some(ACME));
    person(&conn, ERIKA, "Erika", "Privat", None);
    person(&conn, PAULA, "Paula", "Zahlt", None);

    invoice(&conn, "inv-acme", ACME, "issued");
    invoice(&conn, "inv-erika", ERIKA, "draft");
    invoice(&conn, "inv-paula", PAULA, "paid");

    field(&conn, BOTH, BOTH_COL, "region", "both", 1);
    field(&conn, FIRM, FIRM_COL, "branche", "company", 2);
    field(&conn, PERS, PERS_COL, "hobby", "person", 3);
    value(&conn, ACME, BOTH_COL, "nord");
    value(&conn, MAX, BOTH_COL, "sued");
    value(&conn, ERIKA, BOTH_COL, "nord");
    value(&conn, ACME, FIRM_COL, "nord");
    value(&conn, MAX, PERS_COL, "nord");
    conn.execute(
        "INSERT INTO list_views (list, columns, sort) VALUES ('contacts', ?1, ?2),
           ('customers', ?1, ?2)",
        params![
            format!(r#"["name","{BOTH}"]"#),
            format!(r#"{{"column":"{BOTH}","descending":false}}"#)
        ],
    )
    .unwrap();

    billings_core::db::migrate(&mut conn).unwrap();
    (dir, conn)
}

fn new_field(conn: &Connection) -> (String, String) {
    conn.query_row(
        "SELECT id, column_name FROM custom_fields WHERE model = 'customer' AND key = 'region'
           AND applies_to = 'person'",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .unwrap()
}

fn cell(conn: &Connection, customer: &str, column: &str) -> Option<String> {
    conn.query_row(
        &format!("SELECT \"{column}\" FROM customers_x WHERE customer_id = ?1"),
        [customer],
        |r| r.get(0),
    )
    .unwrap_or(None)
}

#[test]
fn migration_reaches_latest_version() {
    let (_dir, conn) = migrated();
    let v: i64 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v, 16);
    assert_eq!(v, 15);
}

#[test]
fn both_fields_are_split_without_losing_values() {
    let (_dir, conn) = migrated();
    let both: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM custom_fields WHERE applies_to = 'both' AND model = 'customer'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(both, 0);
    let applies: String = conn
        .query_row(
            "SELECT applies_to FROM custom_fields WHERE id = ?1",
            [BOTH],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(applies, "company");

    let (id, column) = new_field(&conn);
    assert_ne!(id, BOTH);
    assert_ne!(column, BOTH_COL);
    let copied: (String, String, i64, String, i64, i64, String) = conn
        .query_row(
            "SELECT label, field_type, required, options, show_on_documents, position, key
             FROM custom_fields WHERE id = ?1",
            [&id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            },
        )
        .unwrap();
    let original: (String, String, i64, String, i64, i64, String) = conn
        .query_row(
            "SELECT label, field_type, required, options, show_on_documents, position, key
             FROM custom_fields WHERE id = ?1",
            [BOTH],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(copied, original);

    // Jede Zeile hat ihren Wert im Feld ihrer Art.
    assert_eq!(cell(&conn, ACME, BOTH_COL).as_deref(), Some("nord"));
    assert_eq!(cell(&conn, ACME, &column), None);
    assert_eq!(cell(&conn, MAX, BOTH_COL), None);
    assert_eq!(cell(&conn, MAX, &column).as_deref(), Some("sued"));
    assert_eq!(cell(&conn, ERIKA, BOTH_COL), None);
    assert_eq!(cell(&conn, ERIKA, &column).as_deref(), Some("nord"));
    // Felder nur einer Art bleiben, wie sie sind.
    assert_eq!(cell(&conn, ACME, FIRM_COL).as_deref(), Some("nord"));
    assert_eq!(cell(&conn, MAX, PERS_COL).as_deref(), Some("nord"));
    let pers_applies: String = conn
        .query_row(
            "SELECT applies_to FROM custom_fields WHERE id = ?1",
            [PERS],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(pers_applies, "person");
}

#[test]
fn split_writes_revision_and_moves_contact_list_view() {
    let (dir, conn) = migrated();
    let (id, _) = new_field(&conn);
    let (columns, sort): (String, String) = conn
        .query_row(
            "SELECT columns, sort FROM list_views WHERE list = 'contacts'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert!(
        columns.contains(&id) && !columns.contains(BOTH),
        "{columns}"
    );
    assert!(sort.contains(&id), "{sort}");
    let firms: String = conn
        .query_row(
            "SELECT columns FROM list_views WHERE list = 'customers'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(firms.contains(BOTH));
    drop(conn);

    let core = Core::open(dir.path()).unwrap();
    let revs = core.custom_fields().revisions().unwrap();
    let created = revs
        .iter()
        .find(|r| r.field_id.to_string() == id)
        .expect("Revision für das neue Feld");
    assert_eq!(created.kind, RevisionKind::FieldCreated);
    assert_eq!(created.model, CustomModel::Person);

    // Über die API: getrennte Modelle.
    let firm: Vec<String> = core
        .custom_fields()
        .fields(CustomModel::Company)
        .unwrap()
        .into_iter()
        .map(|f| f.key)
        .collect();
    assert_eq!(firm, ["region", "branche"]);
    let pers = core.custom_fields().fields(CustomModel::Person).unwrap();
    let keys: Vec<&str> = pers.iter().map(|f| f.key.as_str()).collect();
    assert_eq!(keys, ["region", "hobby"]);
    assert!(
        pers.iter()
            .all(|f| f.model == CustomModel::Person && f.applies_to == Some(AppliesTo::Person))
    );
}

#[test]
fn keys_are_unique_per_model_and_kind() {
    let (dir, conn) = migrated();
    drop(conn);
    let core = Core::open(dir.path()).unwrap();
    let input = |key: &str| FieldInput {
        label: "Neu".into(),
        key: Some(key.into()),
        field_type: FieldType::Text,
        required: false,
        options: Vec::new(),
        link_model: None,
        show_on_documents: false,
        applies_to: None,
    };
    assert!(
        core.custom_fields()
            .create_field(CustomModel::Company, input("branche"))
            .is_err()
    );
    let f = core
        .custom_fields()
        .create_field(CustomModel::Person, input("branche"))
        .unwrap();
    assert_eq!(f.model, CustomModel::Person);
}

#[test]
fn placeholders_resolve_as_before() {
    let (_dir, conn) = migrated();
    let id = |s: &str| uuid::Uuid::parse_str(s).unwrap();
    let get = |recipient: &str, attention: Option<&str>, key: &str| {
        document_values(
            &conn,
            &[(CustomModel::Customer, Some(id(recipient)))],
            attention.map(id),
            "EUR",
        )
        .unwrap()
        .0
        .get(key)
        .cloned()
        .unwrap_or_else(|| panic!("{key} unbekannt"))
    };
    assert_eq!(
        get(ACME, Some(MAX), "kunde.region").as_deref(),
        Some("Nord")
    );
    assert_eq!(
        get(ACME, Some(MAX), "ansprechpartner.region").as_deref(),
        Some("Süd")
    );
    assert_eq!(get(ERIKA, None, "kunde.region").as_deref(), Some("Nord"));
    assert_eq!(
        get(ACME, Some(MAX), "kunde.branche").as_deref(),
        Some("Nord")
    );
    assert_eq!(
        get(ACME, Some(MAX), "ansprechpartner.hobby").as_deref(),
        Some("Nord")
    );
    // Bekannt, aber leer: Firmenfeld am Ansprechpartner, Personenfeld an der Firma.
    assert_eq!(get(ACME, Some(MAX), "ansprechpartner.branche"), None);
    assert_eq!(get(ACME, Some(MAX), "kunde.hobby"), None);
}

#[test]
fn initial_status_from_issued_invoices() {
    let (dir, conn) = migrated();
    drop(conn);
    let core = Core::open(dir.path()).unwrap();
    let label = |id: &str, model: CrmModel| {
        let c = core
            .customers()
            .get(uuid::Uuid::parse_str(id).unwrap())
            .unwrap();
        let s = core.statuses().list(model).unwrap();
        s.into_iter()
            .find(|s| Some(s.id) == c.status_id)
            .map(|s| s.label)
            .unwrap()
    };
    assert_eq!(label(ACME, CrmModel::Company), "Kunde");
    assert_eq!(label(BETA, CrmModel::Company), "Lead");
    assert_eq!(label(MAX, CrmModel::Person), "Lead");
    assert_eq!(label(ERIKA, CrmModel::Person), "Lead");
    assert_eq!(label(PAULA, CrmModel::Person), "Kunde");
    for model in [CrmModel::Company, CrmModel::Person] {
        let kunde = core
            .statuses()
            .list(model)
            .unwrap()
            .into_iter()
            .find(|s| s.label == "Kunde")
            .unwrap()
            .id;
        assert_eq!(
            core.statuses().after_first_invoice(model).unwrap(),
            Some(kunde)
        );
    }
    let log = core
        .customers()
        .changes(uuid::Uuid::parse_str(ACME).unwrap())
        .unwrap();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].field, "status");
    assert_eq!(log[0].new_value, "Kunde");
    assert_eq!(
        log[0].source,
        billings_core::model::crm::ChangeSource::Migration
    );
}

#[test]
fn fresh_database_reaches_latest_version_with_statuses() {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::open(dir.path()).unwrap();
    assert_eq!(core.statuses().list(CrmModel::Company).unwrap().len(), 4);
    let conn = Connection::open(core.db_path()).unwrap();
    let v: i64 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v, 16);
    assert_eq!(v, 15);
}

#[test]
fn split_revision_cannot_be_undone() {
    let (dir, conn) = migrated();
    let (id, _) = new_field(&conn);
    drop(conn);
    let core = Core::open(dir.path()).unwrap();
    let rev = core
        .custom_fields()
        .revisions()
        .unwrap()
        .into_iter()
        .find(|r| r.field_id.to_string() == id)
        .unwrap();
    assert!(!rev.undoable);
    let err = core.custom_fields().undo(rev.nr).unwrap_err();
    match err {
        billings_core::error::CoreError::Validation(issues) => {
            assert!(
                issues[0].message.contains("Aufteilung"),
                "{}",
                issues[0].message
            );
        }
        other => panic!("{other:?}"),
    }
    let pers = core.custom_fields().fields(CustomModel::Person).unwrap();
    assert!(
        pers.iter().any(|f| f.id.to_string() == id
            && f.status == billings_core::model::custom::FieldStatus::Active)
    );
}
