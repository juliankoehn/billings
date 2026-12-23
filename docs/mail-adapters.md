# Mailversand und Mail-Adapter

Billings bereitet Rechnungsmails nur vor: Die Mail liegt mit Empfänger, Betreff, Text und dem Rechnungs-PDF als
Anhang im Mailprogramm, abgesendet wird dort. Es gibt keinen SMTP-Versand.

## Ablauf

1. Einstellungen → *E-Mail-Versand*: Mailprogramm, Konten für Rechnungen und Angebote (nur wo der Adapter Konten kennt; Angebote sonst wie Rechnungen) und die
   Vorlage (Betreff und Text mit Platzhaltern `{Nummer}`, `{Kunde}`, `{Betrag}`, `{Datum}`, `{Faellig}`, `{Firma}`).
   Unbekannte Platzhalter bleiben unverändert stehen.
2. Ist ein Mailprogramm gewählt, zeigt die gestellte Rechnung den Button „Per Mail senden“.
3. `invoices_compose_mail` (Tauri) → `Core::mail().compose_invoice(id, client)`: rendert die Vorlage, nimmt die
   E-Mail-Adresse des Kunden (aus dem Snapshot der Rechnung) und das bereits erzeugte PDF und ruft `MailClient::compose`.

Mailprogramm und Konto gelten je Rechner (Tabelle `mail_settings`, Schlüssel `machine_id`); die Vorlage liegt in den
allgemeinen Einstellungen (`invoiceMailSubject`, `invoiceMailBody`).

Angebote laufen gleich (`offers_compose_mail` → `compose_offer`), sobald sie abgeschlossen sind. Weil ein
Angebot keine gespeicherte PDF-Datei hat, wird sie dafür unter `mail/` im Datenverzeichnis erzeugt.

## Aufbau

| Teil | Ort |
| --- | --- |
| Trait `MailClient`, `MailDraft`, `MailAccount` | `crates/billings-core/src/mail/mod.rs` |
| Platzhalter | `crates/billings-core/src/mail/template.rs` |
| Befehlsbau (AppleScript, Argumente) – reine Funktionen | `crates/billings-core/src/mail/commands.rs` |
| Referenzadapter und Vertragstest | `mail/memory.rs`, `mail/contract.rs` |
| Service (Einstellungen, Vorlage, Übergabe) | `crates/billings-core/src/services/mail.rs` |
| Adapter, die Prozesse starten | `apps/desktop/src-tauri/src/mail_clients.rs` |
| Tauri-Befehle | `apps/desktop/src-tauri/src/mail.rs` |

Vorhandene Adapter: Apple Mail (`apple-mail`, `osascript`), Outlook für Mac (`outlook-mac`, `osascript`), Outlook
für Windows (`outlook-windows`, `OUTLOOK.EXE /c ipm.note /m … /a …`), Standardmailprogramm unter Linux
(`xdg-email`, `--attach`) und Thunderbird (`thunderbird`, `-compose`).

## Einen weiteren Adapter anbinden

1. **Befehlsbau im Core** (`mail/commands.rs`): eine reine Funktion `MailDraft → Skript/Argumente`, mit Test in
   `crates/billings-core/tests/mail.rs` (Quoting, Umlaute, Leerzeichen im Pfad, nie senden).
2. **Adapter in der App** (`mail_clients.rs`): `impl MailClient` mit
   - `id()`: stabile, kleingeschriebene Kennung (wird je Rechner gespeichert, nie umbenennen),
   - `available()`: Programm vorhanden? Prüfen ohne es zu starten,
   - `accounts()`: Konten oder leere Liste, wenn das Programm keine Wahl erlaubt,
   - `compose()`: Programm mit dem Entwurf starten; nur vorbereiten, nie senden; Fehler als `MailError`.
3. **Eintragen** in `all()` unter der passenden Plattform. Für den Konten-Auswahlschalter in der Oberfläche
   `supports_accounts` in `mail::mail_clients` setzen.
4. Nichts im Frontend ändern: Die Liste kommt über `mailClients()` aus dem Backend.

`mail::contract::assert_mail_client_contract` prüft die Regeln des Traits für Adapter, die ohne echtes Programm
laufen können; Adapter, die Prozesse starten, bleiben dünn und werden über die reinen Befehlsbauer getestet.
