-- Legacy-Schema: schema-only pg_dump der lokalen Dev-DB (von Hibernate ddl-auto=update erzeugt),
-- bereinigt, plus Beispieldaten. Wird in tests/migrations.rs vor der Baseline eingespielt.
CREATE SCHEMA data;
CREATE TABLE data.app_user (
    id uuid NOT NULL,
    email character varying(255) NOT NULL,
    password_hash character varying(255),
    first_name character varying(255) NOT NULL,
    last_name character varying(255),
    avatar_url character varying(255),
    provider character varying(255) NOT NULL,
    enabled boolean DEFAULT true,
    date_created timestamp without time zone DEFAULT CURRENT_TIMESTAMP,
    email_verified boolean DEFAULT true NOT NULL
);
CREATE TABLE data.linked_identity (
    id uuid NOT NULL,
    date_created timestamp(6) with time zone,
    provider character varying(255) NOT NULL,
    subject_id character varying(255) NOT NULL,
    user_id uuid NOT NULL,
    CONSTRAINT linked_identity_provider_check CHECK (((provider)::text = ANY ((ARRAY['LOCAL'::character varying, 'GOOGLE'::character varying, 'GITHUB'::character varying])::text[])))
);
CREATE TABLE data.notification_log (
    id uuid NOT NULL,
    sent_at timestamp(6) with time zone,
    type character varying(255) NOT NULL,
    recipient_id uuid NOT NULL,
    task_id uuid NOT NULL,
    CONSTRAINT notification_log_type_check CHECK (((type)::text = ANY ((ARRAY['REMINDER'::character varying, 'OVERDUE'::character varying])::text[])))
);
CREATE TABLE data.notification_settings (
    id uuid NOT NULL,
    email_enabled boolean DEFAULT true NOT NULL,
    push_enabled boolean DEFAULT true NOT NULL,
    reminder_lead_time character varying(32) DEFAULT 'TWENTY_FOUR_HOURS'::character varying NOT NULL,
    user_id uuid NOT NULL,
    CONSTRAINT notification_settings_reminder_lead_time_check CHECK (((reminder_lead_time)::text = ANY ((ARRAY['AT_DUE_TIME'::character varying, 'ONE_HOUR'::character varying, 'SIX_HOURS'::character varying, 'TWENTY_FOUR_HOURS'::character varying, 'THREE_DAYS'::character varying])::text[])))
);
CREATE TABLE data.password_reset_token (
    id uuid NOT NULL,
    date_created timestamp(6) with time zone,
    expires_at timestamp(6) with time zone NOT NULL,
    token character varying(255) NOT NULL,
    user_id uuid NOT NULL
);
CREATE TABLE data.project (
    id uuid NOT NULL,
    date_created timestamp(6) with time zone,
    is_archived boolean DEFAULT false NOT NULL,
    name character varying(60) NOT NULL,
    group_id uuid
);
CREATE TABLE data.push_subscription (
    id uuid NOT NULL,
    auth_key character varying(255) NOT NULL,
    date_created timestamp(6) with time zone,
    endpoint character varying(1024) NOT NULL,
    p256dh_key character varying(255) NOT NULL,
    user_id uuid NOT NULL
);
CREATE TABLE data.refresh_token (
    id uuid NOT NULL,
    date_created timestamp(6) with time zone,
    expires_at timestamp(6) with time zone NOT NULL,
    ip_address character varying(255),
    revoked boolean NOT NULL,
    session_id uuid NOT NULL,
    token_hash character varying(255) NOT NULL,
    user_agent character varying(255),
    user_id uuid NOT NULL
);
CREATE TABLE data.task (
    id uuid NOT NULL,
    name character varying(255) NOT NULL,
    category character varying(255) NOT NULL,
    frequency character varying(255) NOT NULL,
    description character varying(255),
    date_until timestamp without time zone,
    progress double precision,
    date_created timestamp without time zone DEFAULT CURRENT_TIMESTAMP,
    days_in_span integer,
    amount_did integer,
    is_favorite boolean DEFAULT false,
    is_archived boolean DEFAULT false,
    duration_minutes integer DEFAULT 60,
    start_time timestamp without time zone DEFAULT CURRENT_TIMESTAMP,
    user_id uuid,
    last_amount_did_at timestamp(6) with time zone,
    updated_at timestamp(6) with time zone,
    completed_by uuid,
    created_by_id uuid,
    project_id uuid
);
CREATE TABLE data.task_archived_by (
    task_id uuid NOT NULL,
    user_id uuid NOT NULL
);
CREATE TABLE data.task_assignee (
    task_id uuid NOT NULL,
    user_id uuid NOT NULL
);
CREATE TABLE data.task_completion (
    task_id uuid NOT NULL,
    completion_date date
);
CREATE TABLE data.task_group (
    id uuid NOT NULL,
    date_created timestamp(6) with time zone,
    invite_code character varying(255) NOT NULL,
    name character varying(60) NOT NULL,
    created_by uuid
);
CREATE TABLE data.task_group_member (
    group_id uuid NOT NULL,
    user_id uuid NOT NULL
);
CREATE TABLE data.task_hidden_for (
    task_id uuid NOT NULL,
    user_id uuid NOT NULL
);
CREATE TABLE data.task_reminder_override (
    id uuid NOT NULL,
    reminder_lead_time character varying(255) NOT NULL,
    task_id uuid NOT NULL,
    user_id uuid NOT NULL,
    CONSTRAINT task_reminder_override_reminder_lead_time_check CHECK (((reminder_lead_time)::text = ANY ((ARRAY['AT_DUE_TIME'::character varying, 'ONE_HOUR'::character varying, 'SIX_HOURS'::character varying, 'TWENTY_FOUR_HOURS'::character varying, 'THREE_DAYS'::character varying])::text[])))
);
CREATE TABLE data.user_privacy_settings (
    id uuid NOT NULL,
    analytics_opt_in boolean DEFAULT true NOT NULL,
    profile_visibility character varying(255) NOT NULL,
    user_id uuid NOT NULL,
    CONSTRAINT user_privacy_settings_profile_visibility_check CHECK (((profile_visibility)::text = ANY ((ARRAY['VISIBLE'::character varying, 'HIDDEN'::character varying])::text[])))
);
CREATE TABLE data.verification_token (
    id uuid NOT NULL,
    date_created timestamp(6) with time zone,
    expires_at timestamp(6) with time zone NOT NULL,
    token character varying(255) NOT NULL,
    user_id uuid NOT NULL
);
ALTER TABLE ONLY data.app_user
    ADD CONSTRAINT app_user_email_key UNIQUE (email);
ALTER TABLE ONLY data.app_user
    ADD CONSTRAINT app_user_pkey PRIMARY KEY (id);
ALTER TABLE ONLY data.linked_identity
    ADD CONSTRAINT linked_identity_pkey PRIMARY KEY (id);
ALTER TABLE ONLY data.notification_log
    ADD CONSTRAINT notification_log_pkey PRIMARY KEY (id);
ALTER TABLE ONLY data.notification_settings
    ADD CONSTRAINT notification_settings_pkey PRIMARY KEY (id);
ALTER TABLE ONLY data.password_reset_token
    ADD CONSTRAINT password_reset_token_pkey PRIMARY KEY (id);
ALTER TABLE ONLY data.project
    ADD CONSTRAINT project_pkey PRIMARY KEY (id);
ALTER TABLE ONLY data.push_subscription
    ADD CONSTRAINT push_subscription_pkey PRIMARY KEY (id);
ALTER TABLE ONLY data.refresh_token
    ADD CONSTRAINT refresh_token_pkey PRIMARY KEY (id);
ALTER TABLE ONLY data.task_archived_by
    ADD CONSTRAINT task_archived_by_pkey PRIMARY KEY (task_id, user_id);
ALTER TABLE ONLY data.task_assignee
    ADD CONSTRAINT task_assignee_pkey PRIMARY KEY (task_id, user_id);
ALTER TABLE ONLY data.task_group_member
    ADD CONSTRAINT task_group_member_pkey PRIMARY KEY (group_id, user_id);
ALTER TABLE ONLY data.task_group
    ADD CONSTRAINT task_group_pkey PRIMARY KEY (id);
ALTER TABLE ONLY data.task_hidden_for
    ADD CONSTRAINT task_hidden_for_pkey PRIMARY KEY (task_id, user_id);
ALTER TABLE ONLY data.task
    ADD CONSTRAINT task_pkey PRIMARY KEY (id);
ALTER TABLE ONLY data.task_reminder_override
    ADD CONSTRAINT task_reminder_override_pkey PRIMARY KEY (id);
ALTER TABLE ONLY data.app_user
    ADD CONSTRAINT uk1j9d9a06i600gd43uu3km82jw UNIQUE (email);
ALTER TABLE ONLY data.task_completion
    ADD CONSTRAINT uka7k1yxx2ma3vghvtuexr2tbj7 UNIQUE (task_id, completion_date);
ALTER TABLE ONLY data.task_reminder_override
    ADD CONSTRAINT ukb1gmuse3lpj7q9vvtx2oedru6 UNIQUE (task_id, user_id);
ALTER TABLE ONLY data.password_reset_token
    ADD CONSTRAINT ukg0guo4k8krgpwuagos61oc06j UNIQUE (token);
ALTER TABLE ONLY data.notification_log
    ADD CONSTRAINT ukhg4lvq8nt237dwn4ac8wpdp5w UNIQUE (task_id, recipient_id, type);
ALTER TABLE ONLY data.task_group
    ADD CONSTRAINT ukht0rngj43jrqe5cu2armiglm8 UNIQUE (invite_code);
ALTER TABLE ONLY data.linked_identity
    ADD CONSTRAINT ukj6k7sf3hws0b2413b1m2ayuw2 UNIQUE (provider, subject_id);
ALTER TABLE ONLY data.refresh_token
    ADD CONSTRAINT ukkdj16cltjxdksuyiosdhliveg UNIQUE (token_hash);
ALTER TABLE ONLY data.notification_settings
    ADD CONSTRAINT ukm9ggfvif86mvq5382j88cequn UNIQUE (user_id);
ALTER TABLE ONLY data.verification_token
    ADD CONSTRAINT ukp678btf3r9yu6u8aevyb4ff0m UNIQUE (token);
ALTER TABLE ONLY data.push_subscription
    ADD CONSTRAINT ukqtek2d9716ho69tovncusqi88 UNIQUE (endpoint);
ALTER TABLE ONLY data.user_privacy_settings
    ADD CONSTRAINT ukrwayawskwj036j70o9lpx3dte UNIQUE (user_id);
ALTER TABLE ONLY data.user_privacy_settings
    ADD CONSTRAINT user_privacy_settings_pkey PRIMARY KEY (id);
ALTER TABLE ONLY data.verification_token
    ADD CONSTRAINT verification_token_pkey PRIMARY KEY (id);
ALTER TABLE ONLY data.verification_token
    ADD CONSTRAINT fk1tc78gv9fnf5oyv26e2uy0xy0 FOREIGN KEY (user_id) REFERENCES data.app_user(id);
ALTER TABLE ONLY data.notification_settings
    ADD CONSTRAINT fk2ccll8ew07lo477xnancb5t9v FOREIGN KEY (user_id) REFERENCES data.app_user(id);
ALTER TABLE ONLY data.task_completion
    ADD CONSTRAINT fk2mq03rtqcy5jvlco1co1fco6a FOREIGN KEY (task_id) REFERENCES data.task(id);
ALTER TABLE ONLY data.project
    ADD CONSTRAINT fk3kyun0amgv2g7bcg19cunsgju FOREIGN KEY (group_id) REFERENCES data.task_group(id);
ALTER TABLE ONLY data.task_reminder_override
    ADD CONSTRAINT fk3rpxi1m9co9jske4t7em4bbgo FOREIGN KEY (user_id) REFERENCES data.app_user(id);
ALTER TABLE ONLY data.task_group
    ADD CONSTRAINT fk41pcoosk9t6b0s18whqq4i2ue FOREIGN KEY (created_by) REFERENCES data.app_user(id);
ALTER TABLE ONLY data.task_group_member
    ADD CONSTRAINT fk5fb8g7qqtmlaagwqedobpqida FOREIGN KEY (user_id) REFERENCES data.app_user(id);
ALTER TABLE ONLY data.task_assignee
    ADD CONSTRAINT fk5g8rf427mef2ndks3e4w6nhp5 FOREIGN KEY (task_id) REFERENCES data.task(id);
ALTER TABLE ONLY data.refresh_token
    ADD CONSTRAINT fk5wkt2p042y3lwltk29cvpxuh FOREIGN KEY (user_id) REFERENCES data.app_user(id);
ALTER TABLE ONLY data.push_subscription
    ADD CONSTRAINT fk7g3yn773xv04r7o2klxyy7wf7 FOREIGN KEY (user_id) REFERENCES data.app_user(id);
ALTER TABLE ONLY data.task_group_member
    ADD CONSTRAINT fk9gyntdrf4da1ycr28sq78bf3s FOREIGN KEY (group_id) REFERENCES data.task_group(id);
ALTER TABLE ONLY data.task_assignee
    ADD CONSTRAINT fka1jl2geleulf10obnhamduf4d FOREIGN KEY (user_id) REFERENCES data.app_user(id);
ALTER TABLE ONLY data.notification_log
    ADD CONSTRAINT fkc1ed2cw2yc27b6u9uc3qmijmd FOREIGN KEY (recipient_id) REFERENCES data.app_user(id);
ALTER TABLE ONLY data.user_privacy_settings
    ADD CONSTRAINT fkf0gyp046g00w1afxde7qtfxd9 FOREIGN KEY (user_id) REFERENCES data.app_user(id);
ALTER TABLE ONLY data.task
    ADD CONSTRAINT fkh5wa9ldckqp00hb1emupnqjxw FOREIGN KEY (created_by_id) REFERENCES data.app_user(id);
ALTER TABLE ONLY data.notification_log
    ADD CONSTRAINT fkhcw6y9b0j4t57w38nxomdopdg FOREIGN KEY (task_id) REFERENCES data.task(id);
ALTER TABLE ONLY data.task_hidden_for
    ADD CONSTRAINT fkhvfkfamwg864wsum0jhks67mo FOREIGN KEY (user_id) REFERENCES data.app_user(id);
ALTER TABLE ONLY data.linked_identity
    ADD CONSTRAINT fki6pakquip7upmhyh26qekw0r9 FOREIGN KEY (user_id) REFERENCES data.app_user(id);
ALTER TABLE ONLY data.task
    ADD CONSTRAINT fkk8qrwowg31kx7hp93sru1pdqa FOREIGN KEY (project_id) REFERENCES data.project(id);
ALTER TABLE ONLY data.password_reset_token
    ADD CONSTRAINT fkli7wollcmb8tibymo3s94o57h FOREIGN KEY (user_id) REFERENCES data.app_user(id);
ALTER TABLE ONLY data.task_archived_by
    ADD CONSTRAINT fknd5xt2h28hl9uahii9qv9wrtk FOREIGN KEY (task_id) REFERENCES data.task(id);
ALTER TABLE ONLY data.task_hidden_for
    ADD CONSTRAINT fkoi73kv33pw0chlw0ejj19n07t FOREIGN KEY (task_id) REFERENCES data.task(id);
ALTER TABLE ONLY data.task_archived_by
    ADD CONSTRAINT fkq9t2kgtfm5yhap7gu1edu2ba7 FOREIGN KEY (user_id) REFERENCES data.app_user(id);
ALTER TABLE ONLY data.task
    ADD CONSTRAINT fkrcfga8fh8ylv3ltkpph4iwl9c FOREIGN KEY (completed_by) REFERENCES data.app_user(id);
ALTER TABLE ONLY data.task_reminder_override
    ADD CONSTRAINT fkrquh2dhsd9qrsbuf7ipn70rwp FOREIGN KEY (task_id) REFERENCES data.task(id);
ALTER TABLE ONLY data.task
    ADD CONSTRAINT task_user_id_fkey FOREIGN KEY (user_id) REFERENCES data.app_user(id);
INSERT INTO data.app_user (id, email, first_name, provider)
VALUES ('11111111-1111-1111-1111-111111111111', 'legacy@example.com', 'Legacy', 'LOCAL');
INSERT INTO data.task (id, name, category, frequency, user_id)
VALUES ('22222222-2222-2222-2222-222222222222', 'Legacy-Task', 'HEALTH', 'DAILY', '11111111-1111-1111-1111-111111111111');
