-- Eigenes Konto für Angebote; NULL heißt „wie Rechnungen“ (Spalte account).
ALTER TABLE mail_settings ADD COLUMN offer_account TEXT;
