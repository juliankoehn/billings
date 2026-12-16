//! WebDAV/CardDAV-XML: Anfragekörper bauen und `multistatus` lesen.
//! Namespaces `DAV:` und `urn:ietf:params:xml:ns:carddav` werden aufgelöst,
//! Präfixe sind also egal.

use quick_xml::NsReader;
use quick_xml::escape::{escape, resolve_xml_entity};
use quick_xml::events::Event;
use quick_xml::name::ResolveResult;

const DAV: &str = "DAV:";
const CARDDAV: &str = "urn:ietf:params:xml:ns:carddav";

const HEAD: &str = r#"<?xml version="1.0" encoding="utf-8"?>"#;

pub(crate) fn propfind_principal() -> String {
    format!(
        r#"{HEAD}<D:propfind xmlns:D="DAV:"><D:prop><D:current-user-principal/></D:prop></D:propfind>"#
    )
}

pub(crate) fn propfind_home_set() -> String {
    format!(
        r#"{HEAD}<D:propfind xmlns:D="DAV:" xmlns:C="{CARDDAV}"><D:prop><C:addressbook-home-set/></D:prop></D:propfind>"#
    )
}

pub(crate) fn propfind_collections() -> String {
    format!(
        r#"{HEAD}<D:propfind xmlns:D="DAV:"><D:prop><D:resourcetype/><D:displayname/></D:prop></D:propfind>"#
    )
}

pub(crate) fn propfind_etags() -> String {
    format!(
        r#"{HEAD}<D:propfind xmlns:D="DAV:"><D:prop><D:resourcetype/><D:getetag/></D:prop></D:propfind>"#
    )
}

pub(crate) fn multiget<'a>(hrefs: impl IntoIterator<Item = &'a str>) -> String {
    let mut body = format!(
        r#"{HEAD}<C:addressbook-multiget xmlns:D="DAV:" xmlns:C="{CARDDAV}"><D:prop><D:getetag/><C:address-data/></D:prop>"#
    );
    for h in hrefs {
        body.push_str("<D:href>");
        body.push_str(&escape(h));
        body.push_str("</D:href>");
    }
    body.push_str("</C:addressbook-multiget>");
    body
}

/// Eigenschaften aus den `propstat`-Blöcken mit Status 2xx.
/// Bewusst ohne `Debug`: `address_data` enthält Karteninhalte.
#[derive(Default)]
pub(crate) struct Props {
    pub principal: Option<String>,
    pub home_set: Option<String>,
    pub displayname: Option<String>,
    pub etag: Option<String>,
    pub address_data: Option<String>,
    pub is_collection: bool,
    pub is_addressbook: bool,
}

impl Props {
    fn merge(&mut self, other: Props) {
        self.principal = other.principal.or(self.principal.take());
        self.home_set = other.home_set.or(self.home_set.take());
        self.displayname = other.displayname.or(self.displayname.take());
        self.etag = other.etag.or(self.etag.take());
        self.address_data = other.address_data.or(self.address_data.take());
        self.is_collection |= other.is_collection;
        self.is_addressbook |= other.is_addressbook;
    }
}

#[derive(Default)]
pub(crate) struct DavResponse {
    pub href: String,
    /// Status auf Ebene der `response` (z. B. 404 im multiget).
    pub status: Option<u16>,
    /// `propstat`-Blöcke mit Status außerhalb 2xx (z. B. 404 auf `address-data`).
    pub failed_propstats: Vec<FailedPropstat>,
    pub props: Props,
}

/// Ein `propstat` mit Status außerhalb 2xx.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FailedPropstat {
    pub status: u16,
    /// Ob `address-data` unter den Eigenschaften dieses `propstat` steht.
    pub address_data: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ns {
    Dav,
    CardDav,
    Other,
}

fn status_code(line: &str) -> Option<u16> {
    let mut parts = line.split_whitespace();
    let first = parts.next()?;
    if first.starts_with("HTTP/") {
        parts.next()?.parse().ok()
    } else {
        first.parse().ok()
    }
}

fn is_success(status: Option<u16>) -> bool {
    status.is_none_or(|s| (200..300).contains(&s))
}

/// Liest ein `multistatus`. `Err` bei kaputtem XML.
pub(crate) fn parse_multistatus(xml: &str) -> Result<Vec<DavResponse>, ()> {
    let mut reader = NsReader::from_str(xml);
    let mut stack: Vec<(Ns, String)> = Vec::new();
    let mut text = String::new();
    let mut out = Vec::new();
    let mut resp: Option<DavResponse> = None;
    let mut props = Props::default();
    let mut propstat_status: Option<u16> = None;
    let mut propstat_address_data = false;

    let ns_of = |r: &ResolveResult| match r {
        ResolveResult::Bound(ns) if ns.as_ref() == DAV => Ns::Dav,
        ResolveResult::Bound(ns) if ns.as_ref() == CARDDAV => Ns::CardDav,
        _ => Ns::Other,
    };

    loop {
        let (ns, event) = reader.read_resolved_event().map_err(|_| ())?;
        match event {
            Event::Start(e) => {
                stack.push((ns_of(&ns), e.local_name().as_ref().to_string()));
                text.clear();
                if stack
                    .last()
                    .is_some_and(|(n, l)| *n == Ns::Dav && l == "response")
                {
                    resp = Some(DavResponse::default());
                } else if stack
                    .last()
                    .is_some_and(|(n, l)| *n == Ns::Dav && l == "propstat")
                {
                    props = Props::default();
                    propstat_status = None;
                    propstat_address_data = false;
                }
                if stack
                    .last()
                    .is_some_and(|(n, l)| *n == Ns::CardDav && l == "address-data")
                {
                    propstat_address_data = true;
                }
            }
            Event::Empty(e) => {
                let name = (ns_of(&ns), e.local_name().as_ref().to_string());
                if name.0 == Ns::CardDav && name.1 == "address-data" {
                    propstat_address_data = true;
                }
                resource_type(&stack, &name, &mut props);
            }
            Event::Text(t) => text.push_str(&t.xml10_content()),
            Event::CData(t) => text.push_str(&t.xml10_content()),
            Event::GeneralRef(r) => {
                if let Ok(Some(c)) = r.resolve_char_ref() {
                    text.push(c);
                } else if let Some(s) = resolve_xml_entity(&r.xml10_content()) {
                    text.push_str(s);
                }
            }
            Event::End(_) => {
                let Some(name) = stack.pop() else {
                    return Err(());
                };
                let parent = stack.last();
                let is = |p: Option<&(Ns, String)>, ns: Ns, local: &str| {
                    p.is_some_and(|(n, l)| *n == ns && l == local)
                };
                match (name.0, name.1.as_str()) {
                    (Ns::Dav, "href") => {
                        let v = text.trim().to_string();
                        if is(parent, Ns::Dav, "response") {
                            if let Some(r) = resp.as_mut() {
                                r.href = v;
                            }
                        } else if is(parent, Ns::Dav, "current-user-principal") {
                            props.principal = Some(v);
                        } else if is(parent, Ns::CardDav, "addressbook-home-set") {
                            props.home_set = Some(v);
                        }
                    }
                    (Ns::Dav, "status") => {
                        let code = status_code(text.trim());
                        if is(parent, Ns::Dav, "propstat") {
                            propstat_status = code;
                        } else if is(parent, Ns::Dav, "response")
                            && let Some(r) = resp.as_mut()
                        {
                            r.status = code;
                        }
                    }
                    (Ns::Dav, "displayname") => {
                        props.displayname = Some(text.trim().to_string());
                    }
                    (Ns::Dav, "getetag") => props.etag = Some(text.trim().to_string()),
                    (Ns::CardDav, "address-data") => {
                        props.address_data = Some(std::mem::take(&mut text));
                    }
                    (Ns::Dav, "propstat") => {
                        if let Some(r) = resp.as_mut() {
                            if is_success(propstat_status) {
                                r.props.merge(std::mem::take(&mut props));
                            } else if let Some(code) = propstat_status {
                                r.failed_propstats.push(FailedPropstat {
                                    status: code,
                                    address_data: propstat_address_data,
                                });
                            }
                        }
                        props = Props::default();
                    }
                    (Ns::Dav, "response") => {
                        if let Some(r) = resp.take() {
                            out.push(r);
                        }
                    }
                    _ => resource_type(&stack, &name, &mut props),
                }
                text.clear();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(out)
}

/// `<collection/>` und `<C:addressbook/>` innerhalb von `resourcetype`.
fn resource_type(stack: &[(Ns, String)], name: &(Ns, String), props: &mut Props) {
    let in_type = stack
        .last()
        .is_some_and(|(n, l)| *n == Ns::Dav && l == "resourcetype");
    if !in_type {
        return;
    }
    match (name.0, name.1.as_str()) {
        (Ns::Dav, "collection") => props.is_collection = true,
        (Ns::CardDav, "addressbook") => props.is_addressbook = true,
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_prefixed_and_default_namespaces() {
        let xml = r#"<?xml version="1.0"?>
<d:multistatus xmlns:d="DAV:" xmlns:card="urn:ietf:params:xml:ns:carddav">
  <d:response>
    <d:href>/book/</d:href>
    <d:propstat><d:prop><d:resourcetype><d:collection/><card:addressbook/></d:resourcetype><d:displayname>Privat &amp; Arbeit</d:displayname></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>
  </d:response>
  <d:response>
    <d:href>/book/a.vcf</d:href>
    <d:propstat><d:prop><d:getetag>"1"</d:getetag><card:address-data><![CDATA[BEGIN:VCARD
END:VCARD]]></card:address-data></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>
    <d:propstat><d:prop><d:displayname/></d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat>
  </d:response>
  <d:response><d:href>/book/gone.vcf</d:href><d:status>HTTP/1.1 404 Not Found</d:status></d:response>
</d:multistatus>"#;
        let rs = parse_multistatus(xml).unwrap();
        assert_eq!(rs.len(), 3);
        assert!(rs[0].props.is_collection && rs[0].props.is_addressbook);
        assert_eq!(rs[0].props.displayname.as_deref(), Some("Privat & Arbeit"));
        assert_eq!(rs[1].props.etag.as_deref(), Some("\"1\""));
        assert_eq!(
            rs[1].props.address_data.as_deref(),
            Some("BEGIN:VCARD\nEND:VCARD")
        );
        assert!(rs[1].props.displayname.is_none());
        assert_eq!(
            rs[1].failed_propstats,
            vec![FailedPropstat {
                status: 404,
                address_data: false
            }]
        );
        assert_eq!(rs[2].status, Some(404));
    }

    #[test]
    fn failed_propstat_records_address_data() {
        let xml = r#"<multistatus xmlns="DAV:" xmlns:C="urn:ietf:params:xml:ns:carddav"><response><href>/a</href><propstat><prop><getetag/><C:address-data/></prop><status>HTTP/1.1 404 Not Found</status></propstat></response><response><href>/b</href><propstat><prop><getetag/></prop><status>HTTP/1.1 404 Not Found</status></propstat></response></multistatus>"#;
        let rs = parse_multistatus(xml).unwrap();
        assert_eq!(
            rs[0].failed_propstats,
            vec![FailedPropstat {
                status: 404,
                address_data: true
            }]
        );
        assert_eq!(
            rs[1].failed_propstats,
            vec![FailedPropstat {
                status: 404,
                address_data: false
            }]
        );
    }

    #[test]
    fn char_refs_in_address_data() {
        let xml = r#"<multistatus xmlns="DAV:" xmlns:C="urn:ietf:params:xml:ns:carddav"><response><href>/a</href><propstat><prop><C:address-data>BEGIN:VCARD&#13;
N:M&#252;ller;;;;&#13;
END:VCARD</C:address-data></prop><status>HTTP/1.1 200 OK</status></propstat></response></multistatus>"#;
        let rs = parse_multistatus(xml).unwrap();
        assert_eq!(
            rs[0].props.address_data.as_deref(),
            Some("BEGIN:VCARD\r\nN:Müller;;;;\r\nEND:VCARD")
        );
    }

    #[test]
    fn multiget_escapes_hrefs() {
        let body = multiget(["/a&b.vcf"]);
        assert!(body.contains("<D:href>/a&amp;b.vcf</D:href>"));
    }

    #[test]
    fn broken_xml_is_error() {
        assert!(parse_multistatus("<multistatus xmlns=\"DAV:\"><response></multistatus>").is_err());
    }
}
