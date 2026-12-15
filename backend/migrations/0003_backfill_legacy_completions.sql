-- Etappe 4 von #296: Alt-Fortschritt in Completions umwandeln.
--
-- Vor #152 gab es nur den Zähler `task.amount_did`. Spring hat solche Tasks beim
-- Lesen oder Abhaken lazy in synthetische Completions umgewandelt. Rust kennt
-- diese Sonderlogik nicht (der Fortschritt kommt immer aus `task_completion`),
-- deshalb passiert das hier einmalig.
--
-- Gleiche Regel wie `TaskUtil#backfillLegacyCompletions` in Spring: Anker ist
-- `last_amount_did_at`, sonst `date_created`, sonst heute (UTC). `ONCE` bekommt
-- eine Completion am Anker, alle anderen `amount_did` Completions im Abstand
-- der Frequenz (1/7/30/365 Tage) rückwärts vom Anker. Idempotent: nur persönliche
-- Tasks, die noch keine Completion haben.
INSERT INTO data.task_completion (task_id, completion_date)
SELECT t.id,
       a.anchor_date - (g.i * CASE t.frequency
                                  WHEN 'ONCE' THEN 0
                                  WHEN 'DAILY' THEN 1
                                  WHEN 'WEEKLY' THEN 7
                                  WHEN 'MONTHLY' THEN 30
                                  WHEN 'YEARLY' THEN 365
                              END)
FROM data.task t
CROSS JOIN LATERAL (
    SELECT COALESCE(
        (t.last_amount_did_at AT TIME ZONE 'UTC')::date,
        t.date_created::date,
        (now() AT TIME ZONE 'UTC')::date
    ) AS anchor_date
) a
CROSS JOIN LATERAL generate_series(
    0, CASE WHEN t.frequency = 'ONCE' THEN 0 ELSE t.amount_did - 1 END
) AS g(i)
WHERE t.user_id IS NOT NULL
  AND t.amount_did > 0
  AND t.frequency IN ('ONCE', 'DAILY', 'WEEKLY', 'MONTHLY', 'YEARLY')
  AND NOT EXISTS (SELECT 1 FROM data.task_completion c WHERE c.task_id = t.id)
ON CONFLICT DO NOTHING;
