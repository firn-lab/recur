-- Etappe 3 von #296: Anmeldung über Clerk.
--
-- `clerk_user_id` verknüpft einen Clerk-User mit der lokalen Zeile. Bestehende
-- Konten (Spring) bekommen den Wert beim ersten Clerk-Login per verifizierter
-- E-Mail (siehe `users.rs`).
ALTER TABLE data.app_user ADD COLUMN IF NOT EXISTS clerk_user_id varchar(255);
CREATE UNIQUE INDEX IF NOT EXISTS app_user_clerk_user_id_key ON data.app_user (clerk_user_id);

-- Spalten aus dem Spring-Schema, die Rust liest bzw. beim Anlegen von Usern
-- nicht setzt. Auf Prod existieren sie schon (`ADD COLUMN IF NOT EXISTS` ist dort
-- ein No-op), auf einer frischen DB legt sie die Migration an.
ALTER TABLE data.app_user ADD COLUMN IF NOT EXISTS email_verified boolean NOT NULL DEFAULT true;
ALTER TABLE data.app_user ADD COLUMN IF NOT EXISTS provider varchar(255) NOT NULL DEFAULT 'GOOGLE';
-- Auf Prod ist `provider` NOT NULL ohne Default: ohne diesen Default würde jeder
-- INSERT aus Rust scheitern (Rust schreibt `provider` nie selbst).
ALTER TABLE data.app_user ALTER COLUMN provider SET DEFAULT 'GOOGLE';
