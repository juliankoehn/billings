ALTER TABLE customers ADD COLUMN e_invoice_format TEXT NOT NULL DEFAULT 'zugferd';
ALTER TABLE invoices ADD COLUMN xml_file TEXT;
