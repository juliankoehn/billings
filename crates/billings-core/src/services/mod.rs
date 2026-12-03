pub mod article;
pub mod confirmation;
pub mod customer;
pub mod design;
pub mod installment;
pub mod invoice;
pub mod issue;
pub mod offer;
pub mod offer_pdf;
pub mod project;
pub mod settings;
pub mod time;

use crate::db;
use crate::error::Result;
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

pub struct Core {
    conn: Mutex<Connection>,
    data_dir: PathBuf,
}

impl Core {
    pub fn open(data_dir: &Path) -> Result<Core> {
        std::fs::create_dir_all(data_dir.join("invoices"))?;
        let mut conn = Connection::open(data_dir.join("billings.sqlite3"))?;
        db::configure(&conn)?;
        db::migrate(&mut conn)?;
        Ok(Core {
            conn: Mutex::new(conn),
            data_dir: data_dir.to_path_buf(),
        })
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
}
