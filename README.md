# Billings

Lokale Rechnungssoftware für Freiberufler in Deutschland. Desktop-App (Tauri 2) für Linux, macOS und Windows. Alle Daten liegen in einer SQLite-Datei auf dem eigenen Rechner.

- Rechnungen nach §14 UStG als PDF/A-3 (DIN 5008), unveränderbar nach dem Stellen (GoBD), Storno mit eigener Nummer
- Kunden mit Dashboard, Produkte mit festen Preisen, Duplizieren mit fortgeschriebenem Leistungszeitraum
- Regelbesteuerung, Kleinunternehmer (§19), Reverse Charge, Drittland
- Mehrere Zahlungswege mit GiroCode (EPC-QR) und PayPal-QR
- Automatische, signierte Updates über GitHub Releases (nicht in Containern/Kubernetes)

## Entwicklung

```bash
pnpm install
pnpm dev            # Desktop-App mit Hot Reload
cargo test --workspace
pnpm --filter ui test
```

Struktur: `crates/billings-core` (Fachlogik), `apps/desktop` (Tauri-Hülle), `ui` (Svelte 5 + ui-sdk). Design: `docs/superpowers/specs/2026-11-30-billings-design.md`.

## Releases

Commits folgen Conventional Commits. Release Please pflegt einen Release-PR; nach dem Merge baut die Pipeline Linux-, macOS- und Windows-Pakete und veröffentlicht sie samt `latest.json` für den Updater.

Benötigte Repository-Secrets: `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (leer erlaubt), optional `RELEASE_PLEASE_TOKEN` (damit CI auf Release-PRs läuft).
