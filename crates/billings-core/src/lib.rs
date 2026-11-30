pub mod calc;
pub mod error;
pub mod money;
pub mod numbering;
pub mod period;
pub mod tax;

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
