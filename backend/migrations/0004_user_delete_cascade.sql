-- Etappe 5 von #296: Konto löschen räumt alles Personenbezogene auf.
--
-- Spring hat beim Löschen nur einen Teil der Zeilen aufgeräumt, die per
-- Fremdschlüssel auf `app_user` zeigen (#230, «Ghost-Mitglieder»). Damit
-- `DELETE FROM app_user` künftig vollständig ist, bekommt jeder Fremdschlüssel
-- auf `app_user` eine Löschregel:
--
--   * Spalte NOT NULL (Mitgliedschaften, Tokens, Zuweisungen, Settings, Push,
--     Logs): `ON DELETE CASCADE`, die Zeile gehört dem User.
--   * Spalte nullable (`created_by`, `completed_by`, ...): `ON DELETE SET NULL`,
--     die Zeile gehört auch anderen (z. B. eine Gruppe) und bleibt bestehen.
--
-- `task.user_id` ist nullable und würde damit nur auf NULL gesetzt: Rust löscht
-- die Tasks des Users deshalb vorher explizit (samt Kindzeilen).
--
-- Der Block liest die Fremdschlüssel aus dem Katalog, erfasst also auch Tabellen
-- des Spring-Schemas, die dieses Repository nicht kennt. Idempotent: Schon
-- umgestellte Fremdschlüssel werden übersprungen.
DO $$
DECLARE
    fk record;
BEGIN
    FOR fk IN
        SELECT c.conname, c.conrelid::regclass AS tbl, a.attname AS col, a.attnotnull AS not_null
        FROM pg_constraint c
        JOIN pg_attribute a ON a.attrelid = c.conrelid AND a.attnum = c.conkey[1]
        WHERE c.contype = 'f'
          AND c.confrelid = 'data.app_user'::regclass
          AND cardinality(c.conkey) = 1
          AND c.confdeltype::text <> CASE WHEN a.attnotnull THEN 'c' ELSE 'n' END
    LOOP
        EXECUTE format('ALTER TABLE %s DROP CONSTRAINT %I', fk.tbl, fk.conname);
        EXECUTE format(
            'ALTER TABLE %s ADD CONSTRAINT %I FOREIGN KEY (%I) REFERENCES data.app_user (id) ON DELETE %s',
            fk.tbl, fk.conname, fk.col,
            CASE WHEN fk.not_null THEN 'CASCADE' ELSE 'SET NULL' END
        );
    END LOOP;
END $$;
