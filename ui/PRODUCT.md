# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Julian, freelance software developer and consultant in Germany, VAT-registered (Regelbesteuerung). Uses the app several times a week at his desk on Linux and macOS to write invoices, duplicate recurring monthly invoices (e.g. the same retainer for one client every month), and tick off incoming payments.

## Product Purpose

Local, subscription-free replacement for the macOS app "Billing", which became paid and cloud-bound. Keeps customers, products (fixed-price services and hourly rates) and invoices, produces legally complete German invoices as DIN 5008 PDF/A-3 and locks them once issued (GoBD). Success: an invoice is written, checked against the preview and issued in a minute; open and overdue amounts are visible at a glance.

## Positioning

Runs entirely on the user's machine with data in one SQLite file; no account, no cloud. Optional S3-based sync between machines comes later.

## Operating Context

Desktop window (Tauri) on Linux and macOS, also must run on Windows. Typical sessions: open app, check open/overdue amounts, duplicate last month's invoice, adjust period, issue, open PDF and email it manually. Products in daily use: "Beratung / Softwareentwicklung" at 180 € per hour, "Beirat" as a fixed-price item.

## Capabilities and Constraints

- Customers (companies, freelancers, private persons) with tax mode Inland / EU reverse charge / Drittland.
- Products: title, unit (Stunde, Tag, Monat, Stück, Pauschale), fixed net price, VAT rate; picked into invoice lines and still editable there.
- Invoices: draft → issued (number assigned, snapshot + archived PDF, read-only) → paid; cancellation via Storno invoice; duplicate shifts the service period by one month.
- German UI only, amounts in EUR, German number and date formats.
- Later: recurring invoices, ZUGFeRD/XRechnung, S3 sync, web variant, control via MCP.

## Brand Commitments

- Top navigation, not a side navigation (user decision 2026-12-01).
- Must not look like a generic SaaS dashboard template; must not be colourful.
- UI built with ui-sdk components.

## Evidence on Hand

No logo or brand assets for the app itself yet. Real invoice data lives only in the user's local database; screenshots and demos use labelled sample data.

## Product Principles

1. Money first: open and overdue amounts are the first thing the app shows.
2. An issued invoice is a document, not a form: it reads like the printed page and cannot be edited.
3. The fast path is duplicate → adjust → issue; it must never take more than a few clicks.
4. Quiet, precise, trustworthy: nothing on screen competes with the numbers.
