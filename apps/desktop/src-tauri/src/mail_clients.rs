//! Mail-Adapter der App: starten das Mailprogramm mit den Befehlen aus `billings_core::mail::commands`.
//! Sie bereiten die Mail nur vor; gesendet wird im Mailprogramm. Neue Adapter: siehe `docs/mail-adapters.md`.

use billings_core::mail::commands::{
    apple_mail_script, outlook_mac_script, outlook_windows_args, parse_applescript_list,
    thunderbird_args, xdg_email_args,
};
use billings_core::mail::{MailAccount, MailClient, MailDraft, MailError};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

pub const APPLE_MAIL: &str = "apple-mail";
pub const OUTLOOK_MAC: &str = "outlook-mac";
pub const OUTLOOK_WINDOWS: &str = "outlook-windows";
pub const XDG_EMAIL: &str = "xdg-email";
pub const THUNDERBIRD: &str = "thunderbird";

fn other(e: impl std::fmt::Display) -> MailError {
    MailError::Other(e.to_string())
}

fn check_attachment(d: &MailDraft) -> Result<(), MailError> {
    if d.attachment.is_file() {
        Ok(())
    } else {
        Err(MailError::Other("Anhang nicht gefunden".into()))
    }
}

/// Führt ein AppleScript über `osascript -` aus und liefert die Standardausgabe.
fn osascript(script: &str) -> Result<String, MailError> {
    let mut child = Command::new("osascript")
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(other)?;
    child
        .stdin
        .take()
        .ok_or_else(|| other("kein Stdin"))?
        .write_all(script.as_bytes())
        .map_err(other)?;
    let out = child.wait_with_output().map_err(other)?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(MailError::Other(
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ))
    }
}

/// Sucht ein Programm im `PATH`.
fn on_path(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|p| p.join(name))
        .find(|p| p.is_file())
}

pub struct AppleMail;

impl MailClient for AppleMail {
    fn id(&self) -> &'static str {
        APPLE_MAIL
    }
    fn name(&self) -> String {
        "Apple Mail".into()
    }
    fn available(&self) -> bool {
        cfg!(target_os = "macos") && Path::new("/System/Applications/Mail.app").exists()
    }
    fn accounts(&self) -> Result<Vec<MailAccount>, MailError> {
        if !self.available() {
            return Err(MailError::Unavailable);
        }
        let out = osascript("tell application \"Mail\" to get email addresses of every account")?;
        Ok(parse_applescript_list(&out)
            .into_iter()
            .map(|a| MailAccount {
                id: a.clone(),
                label: a,
            })
            .collect())
    }
    fn compose(&self, draft: &MailDraft) -> Result<(), MailError> {
        if !self.available() {
            return Err(MailError::Unavailable);
        }
        check_attachment(draft)?;
        osascript(&apple_mail_script(draft)).map(|_| ())
    }
}

pub struct OutlookMac;

impl MailClient for OutlookMac {
    fn id(&self) -> &'static str {
        OUTLOOK_MAC
    }
    fn name(&self) -> String {
        "Microsoft Outlook".into()
    }
    fn available(&self) -> bool {
        cfg!(target_os = "macos") && Path::new("/Applications/Microsoft Outlook.app").exists()
    }
    /// Outlook für Mac bietet per Skript keine verlässliche Kontenwahl.
    fn accounts(&self) -> Result<Vec<MailAccount>, MailError> {
        Ok(Vec::new())
    }
    fn compose(&self, draft: &MailDraft) -> Result<(), MailError> {
        if !self.available() {
            return Err(MailError::Unavailable);
        }
        check_attachment(draft)?;
        osascript(&outlook_mac_script(draft)).map(|_| ())
    }
}

pub struct OutlookWindows;

impl OutlookWindows {
    fn exe() -> Option<PathBuf> {
        if !cfg!(windows) {
            return None;
        }
        let roots = ["ProgramFiles", "ProgramFiles(x86)"]
            .iter()
            .filter_map(|v| std::env::var_os(v).map(PathBuf::from));
        for root in roots {
            for office in [
                r"Microsoft Office\root\Office16",
                r"Microsoft Office\Office16",
                r"Microsoft Office\Office15",
            ] {
                let p = root.join(office).join("OUTLOOK.EXE");
                if p.is_file() {
                    return Some(p);
                }
            }
        }
        on_path("OUTLOOK.EXE")
    }
}

impl MailClient for OutlookWindows {
    fn id(&self) -> &'static str {
        OUTLOOK_WINDOWS
    }
    fn name(&self) -> String {
        "Microsoft Outlook".into()
    }
    fn available(&self) -> bool {
        Self::exe().is_some()
    }
    /// Die Kommandozeile von Outlook kennt keine Kontenwahl.
    fn accounts(&self) -> Result<Vec<MailAccount>, MailError> {
        Ok(Vec::new())
    }
    fn compose(&self, draft: &MailDraft) -> Result<(), MailError> {
        let exe = Self::exe().ok_or(MailError::Unavailable)?;
        check_attachment(draft)?;
        Command::new(exe)
            .args(outlook_windows_args(draft))
            .spawn()
            .map(|_| ())
            .map_err(other)
    }
}

/// Standardmailprogramm unter Linux über `xdg-email --attach`.
pub struct XdgEmail;

impl MailClient for XdgEmail {
    fn id(&self) -> &'static str {
        XDG_EMAIL
    }
    fn name(&self) -> String {
        "Standard-Mailprogramm".into()
    }
    fn available(&self) -> bool {
        cfg!(target_os = "linux") && on_path("xdg-email").is_some()
    }
    fn accounts(&self) -> Result<Vec<MailAccount>, MailError> {
        Ok(Vec::new())
    }
    fn compose(&self, draft: &MailDraft) -> Result<(), MailError> {
        if !self.available() {
            return Err(MailError::Unavailable);
        }
        check_attachment(draft)?;
        let out = Command::new("xdg-email")
            .args(xdg_email_args(draft))
            .output()
            .map_err(other)?;
        if out.status.success() {
            Ok(())
        } else {
            Err(MailError::Other(
                String::from_utf8_lossy(&out.stderr).trim().to_string(),
            ))
        }
    }
}

/// Thunderbird direkt über `-compose`, wenn `xdg-email` den Anhang nicht übergibt.
pub struct Thunderbird;

impl MailClient for Thunderbird {
    fn id(&self) -> &'static str {
        THUNDERBIRD
    }
    fn name(&self) -> String {
        "Thunderbird".into()
    }
    fn available(&self) -> bool {
        cfg!(target_os = "linux") && on_path("thunderbird").is_some()
    }
    fn accounts(&self) -> Result<Vec<MailAccount>, MailError> {
        Ok(Vec::new())
    }
    fn compose(&self, draft: &MailDraft) -> Result<(), MailError> {
        let exe = on_path("thunderbird").ok_or(MailError::Unavailable)?;
        check_attachment(draft)?;
        Command::new(exe)
            .args(thunderbird_args(draft))
            .spawn()
            .map(|_| ())
            .map_err(other)
    }
}

/// Alle Adapter, die auf diesem Betriebssystem überhaupt in Frage kommen.
pub fn all() -> Vec<Arc<dyn MailClient>> {
    let mut v: Vec<Arc<dyn MailClient>> = Vec::new();
    if cfg!(target_os = "macos") {
        v.push(Arc::new(AppleMail));
        v.push(Arc::new(OutlookMac));
    } else if cfg!(windows) {
        v.push(Arc::new(OutlookWindows));
    } else {
        v.push(Arc::new(XdgEmail));
        v.push(Arc::new(Thunderbird));
    }
    v
}

pub fn find(id: &str) -> Option<Arc<dyn MailClient>> {
    all().into_iter().find(|c| c.id() == id)
}
