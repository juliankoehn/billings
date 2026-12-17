use crate::error::Result;
use rusqlite::Connection;
use rusqlite::functions::FunctionFlags;

const MIGRATIONS: &[&str] = &[
    include_str!("sql/001_init.sql"),
    include_str!("sql/002_payment_methods.sql"),
    include_str!("sql/003_einvoice.sql"),
    include_str!("sql/004_projects.sql"),
    include_str!("sql/005_offers.sql"),
    include_str!("sql/006_offer_billing.sql"),
    include_str!("sql/007_installments.sql"),
    include_str!("sql/008_contacts.sql"),
    include_str!("sql/009_contact_accounts.sql"),
    include_str!("sql/010_custom_fields.sql"),
];

/// Kleinschreibung nach Unicode, `ß` als `ss`: Grundlage für unabhängige Groß-/Kleinsuche
/// (SQLite-`LIKE` faltet nur ASCII).
pub fn fold_case(s: &str) -> String {
    s.to_lowercase().replace('ß', "ss")
}

pub fn configure(conn: &Connection) -> Result<()> {
    conn.create_scalar_function(
        "fold_case",
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| Ok(ctx.get::<Option<String>>(0)?.map(|s| fold_case(&s))),
    )?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.busy_timeout(std::time::Duration::from_millis(5000))?;
    Ok(())
}

pub fn migrate(conn: &mut Connection) -> Result<()> {
    let current: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}
