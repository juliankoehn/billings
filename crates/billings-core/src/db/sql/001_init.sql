CREATE TABLE settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    data TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE number_sequence (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    next_number INTEGER NOT NULL,
    year INTEGER
);
INSERT INTO number_sequence (id, next_number, year) VALUES (1, 1, NULL);

CREATE TABLE customers (
    id TEXT PRIMARY KEY,
    customer_number TEXT NOT NULL DEFAULT '',
    company_name TEXT NOT NULL DEFAULT '',
    contact_name TEXT NOT NULL DEFAULT '',
    street TEXT NOT NULL DEFAULT '',
    postal_code TEXT NOT NULL DEFAULT '',
    city TEXT NOT NULL DEFAULT '',
    country TEXT NOT NULL DEFAULT 'DE',
    email TEXT NOT NULL DEFAULT '',
    vat_id TEXT NOT NULL DEFAULT '',
    leitweg_id TEXT NOT NULL DEFAULT '',
    note TEXT NOT NULL DEFAULT '',
    tax_mode TEXT NOT NULL,
    payment_days INTEGER,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);

CREATE TABLE articles (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    unit_code TEXT NOT NULL,
    unit_price TEXT NOT NULL,
    tax_rate TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);

CREATE TABLE invoices (
    id TEXT PRIMARY KEY,
    status TEXT NOT NULL,
    kind TEXT NOT NULL,
    number TEXT UNIQUE,
    cancels_id TEXT REFERENCES invoices(id),
    cancelled_by_id TEXT REFERENCES invoices(id),
    customer_id TEXT NOT NULL REFERENCES customers(id),
    invoice_date TEXT NOT NULL,
    service_time TEXT NOT NULL,
    payment_days INTEGER NOT NULL,
    buyer_reference TEXT NOT NULL DEFAULT '',
    order_reference TEXT NOT NULL DEFAULT '',
    intro_text TEXT NOT NULL DEFAULT '',
    closing_text TEXT NOT NULL DEFAULT '',
    snapshot TEXT,
    pdf_file TEXT,
    pdf_sha256 TEXT,
    issued_at TEXT,
    paid_on TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE invoice_lines (
    id TEXT PRIMARY KEY,
    invoice_id TEXT NOT NULL REFERENCES invoices(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    article_id TEXT,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    quantity TEXT NOT NULL,
    unit_code TEXT NOT NULL,
    unit_price TEXT NOT NULL,
    tax_rate TEXT NOT NULL
);
CREATE INDEX invoice_lines_invoice ON invoice_lines(invoice_id, position);
