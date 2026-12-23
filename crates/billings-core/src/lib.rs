pub mod calc;
pub mod contact;
pub mod custom_text;
pub mod db;
pub mod einvoice;
pub mod error;
pub mod letterhead;
pub mod mail;
pub mod model;
pub mod money;
pub mod numbering;
pub mod payment;
pub mod pdf;
pub mod period;
pub mod period_text;
pub mod services;
pub mod tax;

pub use services::Core;

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
