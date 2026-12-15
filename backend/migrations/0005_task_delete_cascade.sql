-- Etappe 8 von #296: Tasks lassen sich auch mit Alt-Zeilen löschen.
--
-- Auf Prod zeigen mehrere Tabellen per Fremdschlüssel ohne Löschregel auf `task`.
-- Drei davon kennt Rust nicht (`task_archived_by`, `task_assignee`, `task_hidden_for`),
-- Spring hat sie aber befüllt, zum Beispiel beim Archivieren eines Tasks. Ohne
-- Regel schlägt `DELETE FROM task` für solche Tasks mit einem Fremdschlüssel-Fehler
-- fehl, also auch «Task endgültig löschen» und «Konto löschen».
--
-- Jeder Fremdschlüssel auf `task` bekommt `ON DELETE CASCADE`: Die Zeilen gehören
-- dem Task. Der Block liest die Fremdschlüssel aus dem Katalog, erfasst also auch
-- Tabellen des Spring-Schemas. Idempotent: Schon umgestellte werden übersprungen.
DO $$
DECLARE
    fk record;
BEGIN
    FOR fk IN
        SELECT c.conname, c.conrelid::regclass AS tbl, a.attname AS col
        FROM pg_constraint c
        JOIN pg_attribute a ON a.attrelid = c.conrelid AND a.attnum = c.conkey[1]
        WHERE c.contype = 'f'
          AND c.confrelid = 'data.task'::regclass
          AND cardinality(c.conkey) = 1
          AND c.confdeltype::text <> 'c'
    LOOP
        EXECUTE format('ALTER TABLE %s DROP CONSTRAINT %I', fk.tbl, fk.conname);
        EXECUTE format(
            'ALTER TABLE %s ADD CONSTRAINT %I FOREIGN KEY (%I) REFERENCES data.task (id) ON DELETE CASCADE',
            fk.tbl, fk.conname, fk.col
        );
    END LOOP;
END $$;
