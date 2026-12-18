//! Reine Befehlsbauer der Adapter: aus einer [`MailDraft`] entstehen Skripte und Argumente.
//! Hier läuft kein Prozess; das erledigen die Adapter in der App. So bleibt das Quoting testbar.

use super::MailDraft;

/// AppleScript-Zeichenfolge: `"…"`, Anführungszeichen und `\` maskiert, Zeilenumbrüche als `linefeed`.
fn applescript_string(s: &str) -> String {
    let lines: Vec<String> = s
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(|l| format!("\"{}\"", l.replace('\\', "\\\\").replace('"', "\\\"")))
        .collect();
    lines.join(" & linefeed & ")
}

/// Skript für Apple Mail: legt eine neue Nachricht an, hängt das PDF an, sendet nie.
pub fn apple_mail_script(d: &MailDraft) -> String {
    let mut s = String::from("tell application \"Mail\"\n");
    s.push_str(&format!(
        "  set m to make new outgoing message with properties {{subject:{}, content:{} & linefeed & linefeed, visible:true}}\n",
        applescript_string(&d.subject),
        applescript_string(&d.body)
    ));
    s.push_str("  tell m\n");
    if let Some(a) = d.account.as_deref().filter(|a| !a.is_empty()) {
        s.push_str(&format!(
            "    set sender of m to {}\n",
            applescript_string(a)
        ));
    }
    for to in &d.to {
        s.push_str(&format!(
            "    make new to recipient at end of to recipients with properties {{address:{}}}\n",
            applescript_string(to)
        ));
    }
    s.push_str(&format!(
        "    make new attachment with properties {{file name:(POSIX file {})}} at after the last paragraph\n",
        applescript_string(&d.attachment.to_string_lossy())
    ));
    s.push_str("  end tell\n  activate\nend tell\n");
    s
}

/// Skript für Outlook auf dem Mac: legt eine Nachricht an und öffnet sie, sendet nie.
pub fn outlook_mac_script(d: &MailDraft) -> String {
    let mut s = String::from("tell application \"Microsoft Outlook\"\n");
    s.push_str(&format!(
        "  set m to make new outgoing message with properties {{subject:{}, plain text content:{}}}\n",
        applescript_string(&d.subject),
        applescript_string(&d.body)
    ));
    for to in &d.to {
        s.push_str(&format!(
            "  make new recipient at m with properties {{email address:{{address:{}}}}}\n",
            applescript_string(to)
        ));
    }
    s.push_str(&format!(
        "  make new attachment at m with properties {{file:(POSIX file {}) as alias}}\n",
        applescript_string(&d.attachment.to_string_lossy())
    ));
    s.push_str("  open m\n  activate\nend tell\n");
    s
}

/// Prozentkodierung für Kommandozeilen- und URL-Werte (alles außer `A-Za-z0-9-_.~`).
fn percent_encode(s: &str, keep: impl Fn(char) -> bool) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() || "-_.~".contains(ch) || keep(ch) {
            out.push(ch);
        } else {
            let mut buf = [0u8; 4];
            for b in ch.encode_utf8(&mut buf).bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

/// Argumente für `OUTLOOK.EXE` unter Windows: `/c ipm.note /m "an&subject=…&body=…" /a Datei`.
pub fn outlook_windows_args(d: &MailDraft) -> Vec<String> {
    let body = d.body.replace("\r\n", "\n").replace('\n', "\r\n");
    let mail = format!(
        "{}&subject={}&body={}",
        d.to.join(";"),
        percent_encode(&d.subject, |_| false),
        percent_encode(&body, |_| false)
    );
    vec![
        "/c".into(),
        "ipm.note".into(),
        "/m".into(),
        mail,
        "/a".into(),
        d.attachment.to_string_lossy().into_owned(),
    ]
}

/// Argumente für `xdg-email` (Standardmailprogramm unter Linux).
pub fn xdg_email_args(d: &MailDraft) -> Vec<String> {
    let mut a = vec![
        "--utf8".to_string(),
        "--subject".into(),
        d.subject.clone(),
        "--body".into(),
        d.body.clone(),
        "--attach".into(),
        d.attachment.to_string_lossy().into_owned(),
    ];
    a.extend(d.to.iter().cloned());
    a
}

/// Argumente für `thunderbird -compose "to='…',subject='…',body='…',attachment='file://…'"`.
pub fn thunderbird_args(d: &MailDraft) -> Vec<String> {
    let value = |s: &str| {
        s.replace("\r\n", "\n")
            .replace('%', "%25")
            .replace('\'', "%27")
            .replace('\n', "%0A")
    };
    let url = format!(
        "file://{}",
        percent_encode(&d.attachment.to_string_lossy(), |c| c == '/')
    );
    vec![
        "-compose".into(),
        format!(
            "to='{}',subject='{}',body='{}',attachment='{}'",
            value(&d.to.join(",")),
            value(&d.subject),
            value(&d.body),
            url
        ),
    ]
}

/// Liest die Ausgabe von `osascript` für eine Textliste (`a@x.de, b@y.de`): getrennt, bereinigt,
/// ohne Duplikate und leere Einträge.
pub fn parse_applescript_list(output: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in output.split(',') {
        let item = item.trim();
        if !item.is_empty() && !out.iter().any(|o| o == item) {
            out.push(item.to_string());
        }
    }
    out
}
