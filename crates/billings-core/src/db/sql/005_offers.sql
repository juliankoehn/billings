CREATE TABLE offers (
    id TEXT PRIMARY KEY,
    number TEXT UNIQUE,
    status TEXT NOT NULL,
    customer_id TEXT NOT NULL REFERENCES customers(id),
    project_id TEXT REFERENCES projects(id),
    offer_date TEXT NOT NULL,
    valid_until TEXT NOT NULL,
    title TEXT NOT NULL DEFAULT '',
    intro_text TEXT NOT NULL DEFAULT '',
    closing_text TEXT NOT NULL DEFAULT '',
    snapshot TEXT,
    accepted_at TEXT,
    billing_mode TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX offers_customer ON offers(customer_id);
CREATE INDEX offers_project ON offers(project_id);

CREATE TABLE offer_lines (
    id TEXT PRIMARY KEY,
    offer_id TEXT NOT NULL REFERENCES offers(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    kind TEXT NOT NULL,
    article_id TEXT,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    quantity TEXT NOT NULL,
    unit_code TEXT NOT NULL,
    unit_price TEXT NOT NULL,
    tax_rate TEXT NOT NULL,
    optional INTEGER NOT NULL DEFAULT 0,
    accepted INTEGER NOT NULL DEFAULT 1
);
CREATE INDEX offer_lines_offer ON offer_lines(offer_id, position);

CREATE TABLE order_confirmations (
    id TEXT PRIMARY KEY,
    offer_id TEXT NOT NULL REFERENCES offers(id),
    number TEXT UNIQUE NOT NULL,
    date TEXT NOT NULL,
    intro_text TEXT NOT NULL DEFAULT '',
    closing_text TEXT NOT NULL DEFAULT '',
    snapshot TEXT NOT NULL,
    pdf_file TEXT,
    pdf_sha256 TEXT,
    created_at TEXT NOT NULL
);
CREATE INDEX order_confirmations_offer ON order_confirmations(offer_id);

ALTER TABLE invoices ADD COLUMN offer_id TEXT REFERENCES offers(id);
CREATE INDEX invoices_offer ON invoices(offer_id);
