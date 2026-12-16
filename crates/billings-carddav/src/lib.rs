//! CardDAV-Adapter für Billings.
pub mod discovery;
pub mod http;
pub mod source;
pub mod vcard;
mod xml;

pub use discovery::{AddressBookInfo, discover};
pub use http::{CardDavError, Credentials};
pub use source::{CardDavSource, PasswordProvider};
pub use vcard::map_vcard;

/// Nur für Tests (Feature `test-util`): Zugänge zum Mock-Server über `http://127.0.0.1`.
/// Produktionspfade lehnen `http://` immer ab.
#[cfg(any(test, feature = "test-util"))]
pub mod testing {
    use crate::http::Policy;
    use crate::{AddressBookInfo, CardDavError, Credentials};

    /// Wie [`crate::discover`], erlaubt aber `http://` zu 127.0.0.1/localhost.
    pub fn discover_allowing_loopback_http(
        start_url: &str,
        creds: &Credentials,
    ) -> Result<Vec<AddressBookInfo>, CardDavError> {
        crate::discovery::discover_with(
            start_url,
            creds,
            Policy {
                allow_loopback_http: true,
                ..Policy::default()
            },
        )
    }
}
