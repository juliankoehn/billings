ALTER TABLE invoice_lines ADD COLUMN offer_line_id TEXT;
CREATE INDEX invoice_lines_offer_line ON invoice_lines(offer_line_id);
