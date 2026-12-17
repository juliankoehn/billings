mod common;
use billings_core::Core;

#[test]
fn migration_8_creates_contact_tables() {
    let t = common::core();
    let conn = rusqlite::Connection::open(t.core.db_path()).unwrap();
    let v: i64 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v, 10);
    for table in ["contact_links", "app_meta"] {
        let n: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?1",
                [table],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1, "{table}");
    }
}

#[test]
fn machine_id_is_stable_across_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let a = Core::open(dir.path()).unwrap().machine_id();
    let b = Core::open(dir.path()).unwrap().machine_id();
    assert_eq!(a, b);
}

#[test]
fn machine_id_differs_between_data_dirs() {
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    assert_ne!(
        Core::open(d1.path()).unwrap().machine_id(),
        Core::open(d2.path()).unwrap().machine_id()
    );
}
