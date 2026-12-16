//! Mock-CardDAV-Server über `tiny_http` auf 127.0.0.1 mit handgeschriebenen,
//! iCloud-ähnlichen Multistatus-Antworten.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use tiny_http::{Header, Response, Server};

/// Eine vom Mock gesehene Anfrage.
#[derive(Clone, Debug)]
pub struct Seen {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Seen {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
    pub fn depth(&self) -> Option<&str> {
        self.header("Depth")
    }
}

pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Reply {
    pub fn multistatus(body: impl Into<String>) -> Reply {
        Reply {
            status: 207,
            headers: vec![("Content-Type".into(), "text/xml; charset=utf-8".into())],
            body: body.into(),
        }
    }
    pub fn status(status: u16) -> Reply {
        Reply {
            status,
            headers: vec![],
            body: String::new(),
        }
    }
    pub fn redirect(status: u16, location: &str) -> Reply {
        Reply {
            status,
            headers: vec![("Location".into(), location.into())],
            body: String::new(),
        }
    }
}

type Handler = Box<dyn FnMut(&Seen) -> Reply + Send>;

pub struct Mock {
    server: Arc<Server>,
    pub base: String,
    log: Arc<Mutex<Vec<Seen>>>,
    handler: Arc<Mutex<Handler>>,
    thread: Option<JoinHandle<()>>,
}

impl Mock {
    pub fn start(handler: impl FnMut(&Seen) -> Reply + Send + 'static) -> Mock {
        let server = Arc::new(Server::http("127.0.0.1:0").expect("mock server"));
        let port = server.server_addr().to_ip().unwrap().port();
        let log: Arc<Mutex<Vec<Seen>>> = Arc::default();
        let handler: Arc<Mutex<Handler>> = Arc::new(Mutex::new(Box::new(handler)));
        let thread = {
            let server = server.clone();
            let log = log.clone();
            let handler = handler.clone();
            std::thread::spawn(move || {
                for mut req in server.incoming_requests() {
                    let mut body = String::new();
                    let _ = req.as_reader().read_to_string(&mut body);
                    let seen = Seen {
                        method: req.method().as_str().to_string(),
                        path: req.url().to_string(),
                        headers: req
                            .headers()
                            .iter()
                            .map(|h| (h.field.as_str().to_string(), h.value.as_str().to_string()))
                            .collect(),
                        body,
                    };
                    log.lock().unwrap().push(seen.clone());
                    let reply = (handler.lock().unwrap())(&seen);
                    let mut res = Response::from_string(reply.body).with_status_code(reply.status);
                    for (k, v) in reply.headers {
                        res.add_header(Header::from_bytes(k.as_bytes(), v.as_bytes()).unwrap());
                    }
                    let _ = req.respond(res);
                }
            })
        };
        Mock {
            server,
            base: format!("http://127.0.0.1:{port}"),
            log,
            handler,
            thread: Some(thread),
        }
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}{}", self.base, path)
    }

    pub fn requests(&self) -> Vec<Seen> {
        self.log.lock().unwrap().clone()
    }

    pub fn count(&self, method: &str) -> usize {
        self.requests()
            .iter()
            .filter(|s| s.method == method)
            .count()
    }

    pub fn set_handler(&self, handler: impl FnMut(&Seen) -> Reply + Send + 'static) {
        *self.handler.lock().unwrap() = Box::new(handler);
    }
}

impl Drop for Mock {
    fn drop(&mut self) {
        self.server.unblock();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

pub const DAV_NS: &str = r#"xmlns="DAV:" xmlns:C="urn:ietf:params:xml:ns:carddav""#;

pub fn ok_propstat(props: &str) -> String {
    format!("<propstat><prop>{props}</prop><status>HTTP/1.1 200 OK</status></propstat>")
}

pub fn multistatus(responses: &[String]) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<multistatus {DAV_NS}>\n{}\n</multistatus>",
        responses.join("\n")
    )
}

/// Antwort auf `current-user-principal`, wie iCloud sie am Startpunkt liefert.
pub fn principal_reply(href: &str, principal: &str) -> Reply {
    Reply::multistatus(multistatus(&[format!(
        "<response><href>{href}</href>{}</response>",
        ok_propstat(&format!(
            "<current-user-principal><href>{principal}</href></current-user-principal>"
        ))
    )]))
}

pub fn home_set_reply(href: &str, home: &str) -> Reply {
    Reply::multistatus(multistatus(&[format!(
        "<response><href>{href}</href>{}</response>",
        ok_propstat(&format!(
            "<C:addressbook-home-set><href>{home}</href></C:addressbook-home-set>"
        ))
    )]))
}

/// Home-Set mit einem Adressbuch `card/` ohne `displayname` (404-propstat wie bei iCloud).
pub fn home_listing_reply(home: &str, books: &[(&str, Option<&str>)]) -> Reply {
    let mut rs = vec![format!(
        "<response><href>{home}</href>{}<propstat><prop><displayname/></prop><status>HTTP/1.1 404 Not Found</status></propstat></response>",
        ok_propstat("<resourcetype><collection/></resourcetype>")
    )];
    for (path, name) in books {
        let name_part = match name {
            Some(n) => ok_propstat(&format!("<displayname>{n}</displayname>")),
            None => "<propstat><prop><displayname/></prop><status>HTTP/1.1 404 Not Found</status></propstat>".into(),
        };
        rs.push(format!(
            "<response><href>{path}</href>{}{name_part}</response>",
            ok_propstat("<resourcetype><collection/><C:addressbook/></resourcetype>")
        ));
    }
    Reply::multistatus(multistatus(&rs))
}

/// Liste der Karten (PROPFIND Depth 1 mit getetag).
pub fn card_listing(book: &str, cards: &[(String, String)]) -> String {
    let mut rs = vec![format!(
        "<response><href>{book}</href>{}</response>",
        ok_propstat(
            "<resourcetype><collection/><C:addressbook/></resourcetype><getetag>\"C=1@U=x\"</getetag>"
        )
    )];
    for (href, etag) in cards {
        rs.push(format!(
            "<response><href>{href}</href>{}</response>",
            ok_propstat(&format!(
                "<resourcetype/><getetag>&quot;{etag}&quot;</getetag>"
            ))
        ));
    }
    multistatus(&rs)
}

pub fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Liest die angefragten hrefs aus einem `addressbook-multiget`.
pub fn requested_hrefs(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(i) = rest.find("href>") {
        let after = &rest[i + 5..];
        let end = after.find('<').unwrap_or(after.len());
        let v = after[..end].trim();
        if !v.is_empty() {
            out.push(v.replace("&amp;", "&"));
        }
        rest = &after[end..];
    }
    out
}

pub fn vcard(uid: &str, given: &str, family: &str, org: &str, email: &str, city: &str) -> String {
    format!(
        "BEGIN:VCARD\r\nVERSION:3.0\r\nPRODID:-//Apple Inc.//iOS 17.2//EN\r\nN:{family};{given};;;\r\nFN:{given} {family}\r\nORG:{org};\r\nitem1.EMAIL;type=INTERNET;type=WORK;type=pref:{email}\r\nitem2.ADR;type=WORK;type=pref:;;Hauptstr. 1;{city};;50667;Deutschland\r\nitem2.X-ABADR:de\r\nUID:{uid}\r\nREV:2026-12-01T10:00:00Z\r\nEND:VCARD\r\n"
    )
}

/// Ein iCloud-artiges Adressbuch hinter dem Mock: Discovery-Pfade plus
/// `PROPFIND Depth: 1` und `REPORT addressbook-multiget` auf `BOOK`.
pub const PRINCIPAL: &str = "/1234567890/principal/";
pub const HOME: &str = "/1234567890/carddav/";
pub const BOOK: &str = "/1234567890/carddav/card/";

#[derive(Default)]
pub struct BookState {
    /// href -> (etag, vCard). Eine `None`-vCard wird gelistet, aber beim multiget mit 404 beantwortet.
    pub cards: BTreeMap<String, (String, Option<String>)>,
    pub multiget_hrefs: Vec<Vec<String>>,
    pub unauthorized: bool,
    /// Status auf Ebene der `response` für einzelne hrefs im multiget (z. B. 404, 503).
    pub item_status: BTreeMap<String, u16>,
    /// Status eines `propstat` für `address-data` (z. B. 403).
    pub propstat_status: BTreeMap<String, u16>,
    /// hrefs, die das multiget stillschweigend weglässt.
    pub omit: Vec<String>,
    /// hrefs, für die das multiget nur ein 404-`propstat` auf `getetag` liefert (ohne `address-data`).
    pub etag_only_404: Vec<String>,
    /// Das multiget antwortet mit prozent-dekodierten hrefs (andere Kodierung als im PROPFIND).
    pub decode_report_hrefs: bool,
}

/// Einfache Prozent-Dekodierung für den Mock.
pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

pub type SharedBook = Arc<Mutex<BookState>>;

pub fn book_handler(state: SharedBook) -> impl FnMut(&Seen) -> Reply + Send + 'static {
    move |req: &Seen| {
        let mut st = state.lock().unwrap();
        if st.unauthorized {
            return Reply::status(401);
        }
        match (req.method.as_str(), req.path.as_str()) {
            ("PROPFIND", "/") => principal_reply("/", PRINCIPAL),
            ("PROPFIND", PRINCIPAL) => home_set_reply(PRINCIPAL, HOME),
            ("PROPFIND", HOME) => home_listing_reply(HOME, &[(BOOK, None)]),
            ("PROPFIND", BOOK) => {
                let cards: Vec<(String, String)> = st
                    .cards
                    .iter()
                    .map(|(h, (e, _))| (h.clone(), e.clone()))
                    .collect();
                Reply::multistatus(card_listing(BOOK, &cards))
            }
            ("REPORT", BOOK) => {
                let hrefs = requested_hrefs(&req.body);
                st.multiget_hrefs.push(hrefs.clone());
                let mut rs = Vec::new();
                for h in hrefs {
                    if st.omit.contains(&h) {
                        continue;
                    }
                    let shown = if st.decode_report_hrefs {
                        percent_decode(&h)
                    } else {
                        h.clone()
                    };
                    if st.etag_only_404.contains(&h) {
                        rs.push(format!(
                            "<response><href>{shown}</href><propstat><prop><getetag/></prop><status>HTTP/1.1 404 Not Found</status></propstat></response>"
                        ));
                        continue;
                    }
                    if let Some(code) = st.item_status.get(&h) {
                        rs.push(format!(
                            "<response><href>{shown}</href><status>HTTP/1.1 {code} X</status></response>"
                        ));
                        continue;
                    }
                    if let Some(code) = st.propstat_status.get(&h) {
                        rs.push(format!(
                            "<response><href>{shown}</href><propstat><prop><C:address-data/></prop><status>HTTP/1.1 {code} X</status></propstat></response>"
                        ));
                        continue;
                    }
                    match st.cards.get(&h) {
                        Some((etag, Some(card))) => rs.push(format!(
                            "<response><href>{shown}</href>{}</response>",
                            ok_propstat(&format!(
                                "<getetag>&quot;{etag}&quot;</getetag><C:address-data>{}</C:address-data>",
                                xml_escape(card).replace('\r', "&#13;")
                            ))
                        )),
                        _ => rs.push(format!(
                            "<response><href>{shown}</href><propstat><prop><getetag/><C:address-data/></prop><status>HTTP/1.1 404 Not Found</status></propstat></response>"
                        )),
                    }
                }
                Reply::multistatus(multistatus(&rs))
            }
            _ => Reply::status(404),
        }
    }
}

pub fn card_href(name: &str) -> String {
    format!("{BOOK}{name}.vcf")
}
