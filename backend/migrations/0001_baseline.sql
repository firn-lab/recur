-- Baseline für die MVP-Tabellen (Etappe 2 von #296).
--
-- Idempotent: Auf einer frischen DB legt sie alles an, auf der bestehenden
-- Prod-/Dev-DB (Schema stammt von Hibernate `ddl-auto=update`) ändert sie nichts
-- an vorhandenen Tabellen. `CREATE TABLE IF NOT EXISTS` überspringt bestehende
-- Tabellen samt ihren Constraints, `ADD COLUMN IF NOT EXISTS` ergänzt nur
-- Spalten, die in älteren Ständen gefehlt haben können.
--
-- Spaltentypen und NULL-Barkeit entsprechen bewusst dem Hibernate-Schema, damit
-- die `query!`-Makros (Compile-Time-Check gegen eine frische DB) dieselben Typen
-- sehen wie auf Prod. Altlasten des Spring-Backends (Gruppen, Tokens,
-- `task.project_id`, `app_user.provider` ...) kommen absichtlich nicht vor und
-- werden nicht angefasst.

CREATE SCHEMA IF NOT EXISTS data;

CREATE TABLE IF NOT EXISTS data.app_user (
    id           uuid PRIMARY KEY,
    email        varchar(255) NOT NULL UNIQUE,
    first_name   varchar(255) NOT NULL,
    last_name    varchar(255),
    avatar_url   varchar(255),
    enabled      boolean DEFAULT true,
    date_created timestamp DEFAULT CURRENT_TIMESTAMP -- ohne Zeitzone, wie in Prod
);

CREATE TABLE IF NOT EXISTS data.task (
    id                 uuid PRIMARY KEY,
    name               varchar(255) NOT NULL,
    category           varchar(255) NOT NULL,
    frequency          varchar(255) NOT NULL,
    description        varchar(255),
    date_until         timestamp,
    progress           double precision,
    date_created       timestamp DEFAULT CURRENT_TIMESTAMP,
    days_in_span       integer,
    amount_did         integer,
    is_favorite        boolean DEFAULT false,
    is_archived        boolean DEFAULT false,
    duration_minutes   integer DEFAULT 60,
    start_time         timestamp DEFAULT CURRENT_TIMESTAMP,
    user_id            uuid REFERENCES data.app_user (id),
    last_amount_did_at timestamptz,
    updated_at         timestamptz
);
ALTER TABLE data.task ADD COLUMN IF NOT EXISTS last_amount_did_at timestamptz;
ALTER TABLE data.task ADD COLUMN IF NOT EXISTS updated_at timestamptz;

CREATE TABLE IF NOT EXISTS data.task_completion (
    task_id         uuid NOT NULL REFERENCES data.task (id),
    completion_date date,
    UNIQUE (task_id, completion_date)
);

CREATE TABLE IF NOT EXISTS data.task_reminder_override (
    id                 uuid PRIMARY KEY,
    task_id            uuid NOT NULL REFERENCES data.task (id),
    user_id            uuid NOT NULL REFERENCES data.app_user (id),
    reminder_lead_time varchar(255) NOT NULL
        CHECK (reminder_lead_time IN ('AT_DUE_TIME', 'ONE_HOUR', 'SIX_HOURS', 'TWENTY_FOUR_HOURS', 'THREE_DAYS')),
    UNIQUE (task_id, user_id)
);

CREATE TABLE IF NOT EXISTS data.notification_settings (
    id                 uuid PRIMARY KEY,
    user_id            uuid NOT NULL UNIQUE REFERENCES data.app_user (id),
    email_enabled      boolean NOT NULL DEFAULT true,
    push_enabled       boolean NOT NULL DEFAULT true,
    reminder_lead_time varchar(32) NOT NULL DEFAULT 'TWENTY_FOUR_HOURS'
        CHECK (reminder_lead_time IN ('AT_DUE_TIME', 'ONE_HOUR', 'SIX_HOURS', 'TWENTY_FOUR_HOURS', 'THREE_DAYS'))
);

CREATE TABLE IF NOT EXISTS data.push_subscription (
    id           uuid PRIMARY KEY,
    user_id      uuid NOT NULL REFERENCES data.app_user (id),
    endpoint     varchar(1024) NOT NULL UNIQUE,
    p256dh_key   varchar(255) NOT NULL,
    auth_key     varchar(255) NOT NULL,
    date_created timestamptz
);

CREATE TABLE IF NOT EXISTS data.notification_log (
    id           uuid PRIMARY KEY,
    task_id      uuid NOT NULL REFERENCES data.task (id),
    recipient_id uuid NOT NULL REFERENCES data.app_user (id),
    type         varchar(255) NOT NULL CHECK (type IN ('REMINDER', 'OVERDUE')),
    sent_at      timestamptz,
    UNIQUE (task_id, recipient_id, type)
);
