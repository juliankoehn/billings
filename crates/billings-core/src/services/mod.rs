pub mod activity;
pub mod article;
pub mod confirmation;
pub mod contact;
pub mod contact_account;
pub(crate) mod contact_company;
pub mod crm;
pub mod custom_fields;
pub mod custom_lifecycle;
pub mod customer;
mod customer_field;
pub mod design;
pub mod installment;
pub mod invoice;
pub mod issue;
pub mod mail;
pub mod offer;
pub mod offer_pdf;
pub mod project;
pub mod recurring;
pub mod report;
pub mod report_export;
pub mod settings;
pub mod system_fields;
pub mod time;
pub mod timeline;

use crate::db;
use crate::error::Result;
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

pub struct Core {
    conn: Mutex<Connection>,
    data_dir: PathBuf,
    machine_id: uuid::Uuid,
}

fn load_or_create_machine_id(conn: &Connection) -> Result<uuid::Uuid> {
    let existing: Option<String> = conn
        .query_row(
            "SELECT value FROM app_meta WHERE key = 'machine_id'",
            [],
            |r| r.get(0),
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            e => Err(e),
        })?;
    if let Some(id) = existing.and_then(|s| uuid::Uuid::parse_str(&s).ok()) {
        return Ok(id);
    }
    let id = uuid::Uuid::now_v7();
    conn.execute(
        "INSERT OR REPLACE INTO app_meta (key, value) VALUES ('machine_id', ?1)",
        [id.to_string()],
    )?;
    Ok(id)
}

impl Core {
    pub fn open(data_dir: &Path) -> Result<Core> {
        std::fs::create_dir_all(data_dir.join("invoices"))?;
        let mut conn = Connection::open(data_dir.join("billings.sqlite3"))?;
        db::configure(&conn)?;
        db::migrate(&mut conn)?;
        custom_fields::verify_schema(&conn)?;
        let machine_id = load_or_create_machine_id(&conn)?;
        Ok(Core {
            conn: Mutex::new(conn),
            data_dir: data_dir.to_path_buf(),
            machine_id,
        })
    }

    /// Kennung dieses Datenordners/Rechners; Verknüpfungen zu Adressbüchern gelten nur hier.
    pub fn machine_id(&self) -> uuid::Uuid {
        self.machine_id
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("billings.sqlite3")
    }

    pub(crate) fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn backup_to(&self, target: &Path) -> Result<()> {
        if let Some(dir) = target.parent() {
            std::fs::create_dir_all(dir)?;
        }
        if target.exists() {
            std::fs::remove_file(target)?;
        }
        self.conn()
            .execute("VACUUM INTO ?1", [target.to_string_lossy()])?;
        Ok(())
    }

    pub fn journal_mode(&self) -> Result<String> {
        Ok(self
            .conn()
            .pragma_query_value(None, "journal_mode", |r| r.get(0))?)
    }

    pub fn design(&self) -> design::DesignService<'_> {
        design::DesignService { core: self }
    }

    pub fn settings(&self) -> settings::SettingsService<'_> {
        settings::SettingsService { core: self }
    }

    pub fn customers(&self) -> customer::CustomerService<'_> {
        customer::CustomerService { core: self }
    }

    pub fn contacts(&self) -> contact::ContactService<'_> {
        contact::ContactService { core: self }
    }

    pub fn recurring(&self) -> recurring::RecurringService<'_> {
        recurring::RecurringService { core: self }
    }

    pub fn mail(&self) -> mail::MailService<'_> {
        mail::MailService { core: self }
    }

    pub fn contact_accounts(&self) -> contact_account::ContactAccountService<'_> {
        contact_account::ContactAccountService { core: self }
    }
}

impl Core {
    pub fn invoices(&self) -> invoice::InvoiceService<'_> {
        invoice::InvoiceService { core: self }
    }
}

impl Core {
    pub fn articles(&self) -> article::ArticleService<'_> {
        article::ArticleService { core: self }
    }

    pub fn projects(&self) -> project::ProjectService<'_> {
        project::ProjectService { core: self }
    }

    pub fn time(&self) -> time::TimeService<'_> {
        time::TimeService { core: self }
    }

    pub fn offers(&self) -> offer::OfferService<'_> {
        offer::OfferService { core: self }
    }

    pub fn reports(&self) -> report::ReportService<'_> {
        report::ReportService { core: self }
    }
}

impl Core {
    pub fn custom_fields(&self) -> custom_fields::CustomFieldService<'_> {
        custom_fields::CustomFieldService { core: self }
    }

    pub fn statuses(&self) -> crm::StatusService<'_> {
        crm::StatusService { core: self }
    }

    pub fn tags(&self) -> crm::TagService<'_> {
        crm::TagService { core: self }
    }

    pub fn activities(&self) -> activity::ActivityService<'_> {
        activity::ActivityService { core: self }
    }

    pub fn activity_types(&self) -> activity::ActivityTypeService<'_> {
        activity::ActivityTypeService { core: self }
    }

    pub fn timeline(&self) -> timeline::TimelineService<'_> {
        timeline::TimelineService { core: self }
    }
}
