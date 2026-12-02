CREATE TABLE projects (
    id TEXT PRIMARY KEY,
    customer_id TEXT NOT NULL REFERENCES customers(id),
    name TEXT NOT NULL,
    number TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    budget_amount TEXT,
    budget_hours TEXT,
    billing_increment_minutes INTEGER NOT NULL DEFAULT 1,
    billable INTEGER NOT NULL DEFAULT 1,
    start_date TEXT,
    end_date TEXT,
    color TEXT NOT NULL,
    include_time_report INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX projects_customer ON projects(customer_id);

CREATE TABLE project_services (
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    article_id TEXT NOT NULL REFERENCES articles(id),
    hourly_rate TEXT,
    position INTEGER NOT NULL,
    PRIMARY KEY (project_id, article_id)
);

CREATE TABLE time_entries (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id),
    date TEXT NOT NULL,
    minutes INTEGER NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    user TEXT NOT NULL DEFAULT '',
    running_since TEXT,
    invoice_id TEXT REFERENCES invoices(id) ON DELETE SET NULL,
    article_id TEXT REFERENCES articles(id),
    billable INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX time_entries_project ON time_entries(project_id);
CREATE INDEX time_entries_invoice ON time_entries(invoice_id);

ALTER TABLE invoices ADD COLUMN project_id TEXT REFERENCES projects(id);
ALTER TABLE invoices ADD COLUMN time_report INTEGER NOT NULL DEFAULT 0;
ALTER TABLE invoices ADD COLUMN billing_increment INTEGER;
CREATE INDEX invoices_project ON invoices(project_id);
ALTER TABLE invoice_lines ADD COLUMN time_entry_ids TEXT NOT NULL DEFAULT '[]';
