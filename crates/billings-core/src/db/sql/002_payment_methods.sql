ALTER TABLE customers ADD COLUMN payment_methods TEXT;
ALTER TABLE invoices ADD COLUMN payment_methods TEXT NOT NULL DEFAULT '[]';
