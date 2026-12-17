use super::Core;
use super::custom_fields::{atomic, write_values};
use super::settings::load_settings;
use crate::error::Result;
use crate::model::article::{Article, ArticleInput};
use crate::model::custom::CustomModel;
use crate::model::{now, parse_ts, parse_uuid, ts};
use rusqlite::{Connection, Row, params};
use rust_decimal::Decimal;
use std::str::FromStr;
use uuid::Uuid;

pub struct ArticleService<'a> {
    pub(crate) core: &'a Core,
}

const COLUMNS: &str =
    "id, title, description, unit_code, unit_price, tax_rate, created_at, updated_at";

fn conv<E: std::error::Error + Send + Sync + 'static>(e: E) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
}

fn from_row(r: &Row) -> rusqlite::Result<Article> {
    Ok(Article {
        id: parse_uuid(&r.get::<_, String>(0)?)?,
        title: r.get(1)?,
        description: r.get(2)?,
        unit_code: r.get(3)?,
        unit_price: Decimal::from_str(&r.get::<_, String>(4)?).map_err(conv)?,
        tax_rate: Decimal::from_str(&r.get::<_, String>(5)?).map_err(conv)?,
        created_at: parse_ts(&r.get::<_, String>(6)?)?,
        updated_at: parse_ts(&r.get::<_, String>(7)?)?,
    })
}

fn load(conn: &Connection, id: Uuid) -> Result<Article> {
    Ok(conn.query_row(
        &format!("SELECT {COLUMNS} FROM articles WHERE id = ?1"),
        [id.to_string()],
        from_row,
    )?)
}

impl ArticleService<'_> {
    pub fn list(&self) -> Result<Vec<Article>> {
        let conn = self.core.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {COLUMNS} FROM articles WHERE deleted_at IS NULL"
        ))?;
        let mut all: Vec<Article> = stmt
            .query_map([], from_row)?
            .collect::<rusqlite::Result<_>>()?;
        all.sort_by_key(|a| a.title.to_lowercase());
        Ok(all)
    }

    pub fn get(&self, id: Uuid) -> Result<Article> {
        load(&self.core.conn(), id)
    }

    pub fn create(&self, input: ArticleInput) -> Result<Article> {
        let conn = self.core.conn();
        input.validate(&load_settings(&conn)?.tax_rates)?;
        let id = Uuid::now_v7();
        atomic(&conn, || {
            conn.execute(
                &format!(
                    "INSERT INTO articles ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)"
                ),
                params![
                    id.to_string(),
                    input.title.trim(),
                    input.description,
                    input.unit_code,
                    input.unit_price.normalize().to_string(),
                    input.tax_rate.normalize().to_string(),
                    ts(now())
                ],
            )?;
            if let Some(values) = &input.custom {
                write_values(&conn, CustomModel::Article, id, values, true)?;
            }
            Ok(())
        })?;
        load(&conn, id)
    }

    pub fn update(&self, id: Uuid, input: ArticleInput) -> Result<Article> {
        let conn = self.core.conn();
        load(&conn, id)?;
        input.validate(&load_settings(&conn)?.tax_rates)?;
        atomic(&conn, || {
            conn.execute(
            "UPDATE articles SET title=?2, description=?3, unit_code=?4, unit_price=?5, tax_rate=?6, updated_at=?7 WHERE id=?1",
            params![
                id.to_string(),
                input.title.trim(),
                input.description,
                input.unit_code,
                input.unit_price.normalize().to_string(),
                input.tax_rate.normalize().to_string(),
                ts(now())
            ],
            )?;
            if let Some(values) = &input.custom {
                write_values(&conn, CustomModel::Article, id, values, true)?;
            }
            Ok(())
        })?;
        load(&conn, id)
    }

    pub fn delete(&self, id: Uuid) -> Result<()> {
        let conn = self.core.conn();
        load(&conn, id)?;
        let users = super::project::projects_using_article(&conn, id)?;
        if !users.is_empty() {
            return Err(crate::error::CoreError::invalid(
                "id",
                format!("Produkt wird in Projekten verwendet: {}", users.join(", ")),
            ));
        }
        conn.execute(
            "UPDATE articles SET deleted_at = ?2 WHERE id = ?1",
            params![id.to_string(), ts(now())],
        )?;
        Ok(())
    }
}
