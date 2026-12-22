//! Migration 014: Notizen werden verlustfrei zu erledigten Aktivitäten vom Typ „Notiz“.

use billings_core::Core;
use billings_core::model::activity::{ActivityEntity, ActivityFilter};
use billings_core::model::custom::{CustomModel, CustomValue};
use chrono::{DateTime, Local, NaiveDate, Utc};
use rusqlite::{Connection, params};
use uuid::Uuid;

const ACME: &str = "00000000-0000-7000-8000-000000000001";
const PROJ: &str = "00000000-0000-7000-8000-000000000002";
const TITLED: &str = "00000000-0000-7000-8000-0000000000a1";
const UNTITLED: &str = "00000000-0000-7000-8000-0000000000a2";
const EMPTY: &str = "00000000-0000-7000-8000-0000000000a3";
const LONG: &str = "00000000-0000-7000-8000-0000000000a4";
const DELETED: &str = "00000000-0000-7000-8000-0000000000a5";
const FIELD: &str = "00000000-0000-7000-8000-0000000000f1";
const LINKF: &str = "00000000-0000-7000-8000-0000000000f2";
const COL: &str = "f_000000000000700080000000000000f1";
const VIEW: &str = "00000000-0000-7000-8000-0000000000c1";
const T: &str = "2026-01-01T00:00:00Z";
const NOTED: &str = "2026-03-04T13:45:00.000000Z";

fn note(conn: &Connection, id: &str, title: &str, body: &str, deleted: bool) {
    conn.execute(
        "INSERT INTO notes (id, title, body, noted_at, created_at, updated_at, deleted_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6)",
        params![id, title, body, NOTED, T, deleted.then_some(T)],
    )
    .unwrap();
}

fn db_at_13() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = Connection::open(dir.path().join("billings.sqlite3")).unwrap();
    billings_core::db::configure(&conn).unwrap();
    billings_core::db::migrate_to(&mut conn, 13).unwrap();
    (dir, conn)
}

fn with_notes() -> (tempfile::TempDir, Connection) {
    let (dir, mut conn) = db_at_13();
    conn.execute(
        "INSERT INTO customers (id, customer_number, company_name, street, postal_code, city,
           country, tax_mode, created_at, updated_at, kind)
         VALUES (?1, 'K-1', 'ACME', 'Weg 1', '10115', 'Berlin', 'DE', 'domestic', ?2, ?2, 'company')",
        params![ACME, T],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO projects (id, customer_id, name, number, status, notes, billable, color,
           created_at, updated_at)
         VALUES (?1, ?2, 'Relaunch', '', 'active', '', 1, '#000000', ?3, ?3)",
        params![PROJ, ACME, T],
    )
    .unwrap();
    note(&conn, TITLED, "Kick-off", "Erster Termin\nmit allen", false);
    note(
        &conn,
        UNTITLED,
        "",
        "  \n  Rückruf Müller  \r\nzweite Zeile",
        false,
    );
    note(&conn, EMPTY, "", "   ", false);
    note(&conn, LONG, "", &"ä".repeat(100), false);
    note(&conn, DELETED, "weg", "", true);
    for (n, entity, id) in [
        (TITLED, "customer", ACME),
        (TITLED, "project", PROJ),
        (UNTITLED, "customer", ACME),
    ] {
        conn.execute(
            "INSERT INTO note_links (note_id, entity, entity_id) VALUES (?1, ?2, ?3)",
            params![n, entity, id],
        )
        .unwrap();
    }
    conn.execute_batch(&format!("ALTER TABLE notes_x ADD COLUMN \"{COL}\" TEXT"))
        .unwrap();
    conn.execute(
        "INSERT INTO custom_fields (id, model, column_name, key, label, field_type, required,
           options, show_on_documents, position, created_at, updated_at)
         VALUES (?1, 'note', ?2, 'kanal', 'Kanal', 'text', 0, '[]', 0, 1, ?3, ?3)",
        params![FIELD, COL, T],
    )
    .unwrap();
    // Ein Firmenfeld, das auf Notizen verweist.
    conn.execute_batch(
        "ALTER TABLE customers_x ADD COLUMN \"f_000000000000700080000000000000f2\" TEXT",
    )
    .unwrap();
    conn.execute(
        "INSERT INTO custom_fields (id, model, column_name, key, label, field_type, required,
           options, link_model, show_on_documents, position, created_at, updated_at, applies_to)
         VALUES (?1, 'customer', 'f_000000000000700080000000000000f2', 'notiz', 'Notiz', 'link',
           0, '[]', 'note', 0, 2, ?2, ?2, 'company')",
        params![LINKF, T],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO custom_schema_revisions (at, kind, model, field_id, before, after)
         VALUES (?1, 'fieldCreated', 'note', ?2, NULL, ?3)",
        params![
            T,
            FIELD,
            format!(r#"{{"id":"{FIELD}","model":"note","linkModel":null}}"#)
        ],
    )
    .unwrap();
    conn.execute(
        &format!("INSERT INTO notes_x (note_id, \"{COL}\") VALUES (?1, 'Telefon')"),
        [TITLED],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO saved_views (id, list, name, columns, sort, filters, position, created_at,
           updated_at)
         VALUES (?1, 'notes', 'Telefonate', ?2, NULL, '[]', 1, ?3, ?3)",
        params![VIEW, format!(r#"["{FIELD}"]"#), T],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO list_views (list, columns, sort) VALUES ('notes', ?1, NULL)",
        [format!(r#"["{FIELD}"]"#)],
    )
    .unwrap();
    billings_core::db::migrate(&mut conn).unwrap();
    (dir, conn)
}

fn uuid(s: &str) -> Uuid {
    Uuid::parse_str(s).unwrap()
}

fn table_exists(conn: &Connection, name: &str) -> bool {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
        [name],
        |r| r.get(0),
    )
    .unwrap()
}

#[test]
fn migration_reaches_latest_version_and_drops_note_tables() {
    let (_dir, conn) = with_notes();
    let v: i64 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v, 16);
    assert_eq!(v, 15);
    for gone in ["notes", "note_links", "notes_x"] {
        assert!(!table_exists(&conn, gone), "{gone}");
    }
    for table in [
        "activity_types",
        "activities",
        "activity_links",
        "activities_x",
    ] {
        assert!(table_exists(&conn, table), "{table}");
    }
    let fk_ok: i64 = conn
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(fk_ok, 0);
}

#[test]
fn notes_become_done_note_activities_without_loss() {
    let (dir, conn) = with_notes();
    drop(conn);
    let core = Core::open(dir.path()).unwrap();
    let note_type = core
        .activity_types()
        .list()
        .unwrap()
        .into_iter()
        .find(|t| t.system_key.as_deref() == Some("note"))
        .unwrap();
    assert!(!note_type.archived, "Notizen existierten: Typ bleibt aktiv");

    let noted: DateTime<Utc> = DateTime::parse_from_rfc3339(NOTED).unwrap().into();
    let local = noted.with_timezone(&Local).naive_local();
    let acts = core.activities();

    let a = acts.get(uuid(TITLED)).unwrap();
    assert_eq!(a.type_id, note_type.id);
    assert_eq!(a.subject, "Kick-off");
    assert_eq!(a.description, "Erster Termin\nmit allen");
    assert_eq!(a.done_at, Some(noted));
    assert_eq!(a.due_date, local.date());
    assert_eq!(
        a.due_time.as_deref(),
        Some(local.format("%H:%M").to_string().as_str())
    );
    assert_eq!(a.remind_offset_minutes, None);
    let mut links: Vec<_> = a.links.iter().map(|l| (l.entity, l.entity_id)).collect();
    links.sort();
    assert_eq!(
        links,
        [
            (ActivityEntity::Customer, uuid(ACME)),
            (ActivityEntity::Project, uuid(PROJ))
        ]
    );
    assert_eq!(
        a.custom.get(FIELD),
        Some(&CustomValue::Text("Telefon".into()))
    );

    let b = acts.get(uuid(UNTITLED)).unwrap();
    assert_eq!(b.subject, "Rückruf Müller");
    assert_eq!(b.description, "  \n  Rückruf Müller  \r\nzweite Zeile");
    assert_eq!(acts.get(uuid(EMPTY)).unwrap().subject, "Notiz");
    let long = acts.get(uuid(LONG)).unwrap();
    assert_eq!(long.subject, "ä".repeat(80));
    assert_eq!(long.description, "ä".repeat(100));
    // Gelöschte Notizen bleiben gelöscht.
    assert!(acts.get(uuid(DELETED)).is_err());
    let all = acts
        .list(
            ActivityFilter::default(),
            NaiveDate::from_ymd_opt(2026, 1, 1)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap(),
        )
        .unwrap();
    assert_eq!(all.len(), 4);
    assert!(all.iter().all(|a| a.done_at.is_some()));

    // Felddefinition, Verweise, Revision, Ansichten.
    let fields = core.custom_fields().fields(CustomModel::Activity).unwrap();
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].id, uuid(FIELD));
    let link_field = core
        .custom_fields()
        .fields(CustomModel::Company)
        .unwrap()
        .into_iter()
        .find(|f| f.id == uuid(LINKF))
        .unwrap();
    assert_eq!(link_field.link_model, Some(CustomModel::Activity));
    let revisions = core.custom_fields().revisions().unwrap();
    let rev = revisions
        .iter()
        .find(|r| r.field_id == uuid(FIELD))
        .unwrap();
    assert_eq!(rev.model, CustomModel::Activity);
    let views = core.custom_fields().views("activities").unwrap();
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].id, uuid(VIEW));
    assert_eq!(views[0].columns, [FIELD.to_string()]);
    assert!(
        core.custom_fields()
            .list_view("activities")
            .unwrap()
            .is_some()
    );
    assert!(core.custom_fields().views("notes").is_err());
}

#[test]
fn without_notes_the_note_type_is_archived() {
    let (dir, mut conn) = db_at_13();
    billings_core::db::migrate(&mut conn).unwrap();
    drop(conn);
    let core = Core::open(dir.path()).unwrap();
    let types = core.activity_types().list().unwrap();
    assert_eq!(types.len(), 6);
    let note = types
        .iter()
        .find(|t| t.system_key.as_deref() == Some("note"))
        .unwrap();
    assert!(note.archived);
    assert!(types.iter().filter(|t| !t.archived).count() == 5);
}

#[test]
fn only_deleted_notes_archive_the_note_type() {
    let (dir, mut conn) = db_at_13();
    note(&conn, DELETED, "weg", "", true);
    billings_core::db::migrate(&mut conn).unwrap();
    drop(conn);
    let core = Core::open(dir.path()).unwrap();
    let note = core
        .activity_types()
        .list()
        .unwrap()
        .into_iter()
        .find(|t| t.system_key.as_deref() == Some("note"))
        .unwrap();
    assert!(
        note.archived,
        "nur gelöschte Notizen: Typ bleibt archiviert"
    );
}

#[test]
fn open_activities_and_pending_reminders_are_indexed() {
    let (_dir, conn) = with_notes();
    let plan = |sql: &str| -> String {
        let mut stmt = conn.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
        stmt.query_map([], |r| r.get::<_, String>(3))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap()
            .join("; ")
    };
    // Wie `ActivityService::counts` (überfällig) bzw. `due_reminders`.
    let open = plan(
        "SELECT COUNT(*) FROM activities
         WHERE deleted_at IS NULL AND done_at IS NULL AND due_date <= '2026-12-18'
           AND (due_date || ' ' || COALESCE(due_time, '09:00') || ':00') < '2026-12-18 10:00:00'",
    );
    assert!(open.contains("activities_open"), "{open}");
    let remind = plan(
        "SELECT id FROM activities
         WHERE deleted_at IS NULL AND done_at IS NULL AND remind_offset_minutes IS NOT NULL
           AND reminded_at IS NULL
           AND datetime(due_date || ' ' || COALESCE(due_time, '09:00'),
                        '-' || remind_offset_minutes || ' minutes') <= '2026-12-18 10:00:00'",
    );
    assert!(remind.contains("activities_remind"), "{remind}");
}
