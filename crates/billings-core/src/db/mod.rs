use crate::error::Result;
use rusqlite::Connection;
use rusqlite::functions::FunctionFlags;

mod migrate_011;
mod migrate_012;
pub(crate) mod migrate_014;

/// Ein Migrationsschritt: SQL, danach optional ein Rust-Schritt in derselben Transaktion.
pub struct Migration {
    pub sql: &'static str,
    pub step: Option<fn(&rusqlite::Transaction) -> Result<()>>,
}

const fn sql(sql: &'static str) -> Migration {
    Migration { sql, step: None }
}

const MIGRATIONS: &[Migration] = &[
    sql(include_str!("sql/001_init.sql")),
    sql(include_str!("sql/002_payment_methods.sql")),
    sql(include_str!("sql/003_einvoice.sql")),
    sql(include_str!("sql/004_projects.sql")),
    sql(include_str!("sql/005_offers.sql")),
    sql(include_str!("sql/006_offer_billing.sql")),
    sql(include_str!("sql/007_installments.sql")),
    sql(include_str!("sql/008_contacts.sql")),
    sql(include_str!("sql/009_contact_accounts.sql")),
    sql(include_str!("sql/010_custom_fields.sql")),
    Migration {
        sql: include_str!("sql/011_companies_contacts.sql"),
        step: Some(migrate_011::run),
    },
    Migration {
        sql: include_str!("sql/012_crm.sql"),
        step: Some(migrate_012::run),
    },
    sql(include_str!("sql/013_crm_notes.sql")),
    Migration {
        sql: include_str!("sql/014_activities.sql"),
        step: Some(migrate_014::run),
    },
    sql(include_str!("sql/015_booking_kinds.sql")),
    sql(include_str!("sql/016_mail_settings.sql")),
    sql(include_str!("sql/017_mail_offer_account.sql")),
    sql(include_str!("sql/018_recurring_invoices.sql")),
    sql(include_str!("sql/019_contact_companies.sql")),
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
    migrate_to(conn, MIGRATIONS.len())
}

/// Wendet die Migrationen bis einschließlich Version `target` an (für Tests älterer Stände).
#[doc(hidden)]
pub fn migrate_to(conn: &mut Connection, target: usize) -> Result<()> {
    let current: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (i, m) in MIGRATIONS
        .iter()
        .enumerate()
        .take(target)
        .skip(current as usize)
    {
        let tx = conn.transaction()?;
        tx.execute_batch(m.sql)?;
        if let Some(step) = m.step {
            step(&tx)?;
        }
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}
