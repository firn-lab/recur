# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

Ritmo (repo and internal identifiers: Recur) — a full-stack habit/task tracker. Backend: Rust / Axum (`backend/`, rewritten from Spring Boot in #296). Frontend: React + TypeScript + Next.js (`frontend/`). Sign-in via Clerk. Postgres via Docker (`database/`).

## Commands

Frontend (`frontend/`, package manager is **yarn**):

- `yarn dev` — start dev server (port 3000)
- `yarn build` — `next build --webpack` (forced off Turbopack, Next 16's default — `@ducanh2912/next-pwa` injects a webpack config that Turbopack rejects)
- `yarn typecheck` — `tsc --noEmit`
- `yarn lint` — Oxlint (`.oxlintrc.json`) first, then ESLint (flat config; `eslint-plugin-oxlint` disables rules Oxlint already covers). `yarn lint:fix` autofixes
- `yarn format` / `yarn format:check` — Prettier (default config, `.prettierrc.json`); not yet applied repo-wide, so `format:check` reports existing files
- No test script or test framework exists in the frontend.

Backend (`backend/`, Cargo; needs `DATABASE_URL` and Clerk values in `backend/.env`, see `.env.example`):

- `cargo run` — run on port 8080, migrates the DB at startup
- `cargo test` — integration tests need Postgres reachable (`docker compose up -d db`), `#[sqlx::test]` creates one throwaway database per test; Clerk is mocked
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps` — what CI checks (`.github/workflows/backend.yml`)
- `scripts/prepare-sqlx.sh` — regenerate the `.sqlx/` cache after changing a `query!` or a migration (against a fresh DB, like CI). Commit the result
- Rust concepts used in the code are explained in [`docs/rust-einstieg.md`](docs/rust-einstieg.md)

Full stack locally: `./start-dev.ps1` (Windows) starts Docker, backend (`cargo run`), and frontend together — but it runs `docker start recur`, so a container/stack named `recur` must already exist (`docker compose up -d` once, first time).

## Architecture

**Backend** (`backend/`) is one Rust crate: `lib.rs` builds the Axum router (so tests call it without a port), `main.rs` only starts the server. Files are grouped by topic (`tasks/`, `users.rs`, `notification_settings.rs`, `push.rs`, `subscriptions.rs`, `reminders.rs`, `auth.rs`, `clerk.rs`); the file table lives in [`backend/README.md`](backend/README.md). Handlers return `Result<_, AppError>` (`error.rs`), request extractors are `AppJson`/`AppPath`/`AppQuery` (`extract.rs`) so rejections use the same JSON error body. SQL uses sqlx `query!`/`query_as!` (checked at compile time, offline cache in `.sqlx/`, never edit it by hand). All tables live in schema `data` (every connection sets `search_path=data`, no `data.` prefix in SQL). Migrations in `backend/migrations/` run at startup and must stay idempotent-safe against the old Hibernate schema; never edit an applied migration, add a new one. Every public item needs a doc comment (`#![warn(missing_docs)]`). Code comments and docs of the backend are in German.

Auth is Clerk only: the frontend sends the session token as `Authorization: Bearer`, `AuthUser` (extractor in `auth.rs`) verifies RS256 signature via JWKS, `iss` and `azp`, and resolves the user by `clerk_user_id`. On the first request the profile comes from the Clerk Backend API; an existing row with the same *verified* email is linked. There are no cookies, no CSRF and no passwords in the database. All task queries are scoped to the authenticated user. Progress is never stored: it is derived from `task_completion` per response (`tasks/progress.rs`). Deleting an account deletes the DB data in one transaction, then the Clerk user (Clerk failure -> 503, a retry finishes it).

`notification_settings.reminder_lead_time` (account level) is only a **default**: the reminder scheduler (`reminders.rs`) resolves the lead time per task as `task_reminder_override` -> `notification_settings` -> 24h. Web push needs `VAPID_PUBLIC_KEY`/`VAPID_PRIVATE_KEY`; without them push and scheduler are off.

Groups/projects and e-mail notifications are not part of the Rust backend (MVP scope, see `docs/Recur-Scope-MVP.md`); the frontend hides groups behind `GROUPS_ENABLED` in `constants/features.ts`.

**Frontend** routing lives in `src/app/` (Next.js App Router — folder structure is the URL structure, `page.tsx` files mark routable segments), but those `page.tsx` files are thin wrappers: actual page logic lives in `src/components/pages/`, which follows atomic design under `src/components/`: `atoms/ molecules/ organisms/ pages/ templates/`, plus `ui/` (shadcn primitives) and `error/`. Path alias `@/` → `src/`. State is plain React Context (`TasksContext`, `AddTaskContext`, `AuthContext`) — no Redux/Zustand. Forms use **Formik + Yup** (not react-hook-form/zod, despite the `schemas/` folder name). Domain types (`Task`, `TaskCategory`, `TaskFrequency`, etc.) live in `types/task.ts`, imported separately from the `taskService.ts` functions that use them (see `types/auth.ts`/`authService.ts` for the same split). All API calls go through the shared axios instance in `services/api.ts`; service functions normalize errors via `extractErrorMessage` and convert dates to ISO instants before sending (backend fields are Java `Instant`).

For which folder a given piece of code (frontend or backend) belongs in, see the "Where things go" section in [`docs/architecture.md`](docs/architecture.md) — don't duplicate that table here.

## Environment

Postgres runs on host port **5436** (not 5432) — see `docker-compose.yml`. Required env vars: backend `backend/.env` needs `DATABASE_URL`, `CLERK_ISSUER`, `CLERK_SECRET_KEY`, `CLERK_AUTHORIZED_PARTIES` (optional: `VAPID_*`, `PORT`); frontend `.env.local` needs `NEXT_PUBLIC_API_URL` (`/api`), `NEXT_PUBLIC_CLERK_PUBLISHABLE_KEY`, `CLERK_SECRET_KEY`. Never print or commit these values. Production runs via `compose.deployment.yml` (Komodo), which builds `backend/` and `frontend/` from the main branch; the Clerk dev instance is used there until a production domain exists.

## Known issues

- Emails are not sent anymore (Clerk sends its own verification/reset mails); the e-mail toggle in `NotificationForm.tsx` has no effect and stays disabled.
- Existing accounts that signed up with a password must use "forgot password" in Clerk (or Google with the same email) on first login. They are linked by verified email.
- Spring-era leftovers in the frontend (e.g. `/oauth2` prefixes in `next.config.ts`) are harmless and can be cleaned up separately.

## Conventions

- DONT CO-AUTHORE COMMITS!
- Git: feature branches `feat/<Area>-<thing>` (or `feat/<Area>/<thing>`), merged into `dev`, which merges into `main`. Commits use a loose bracketed tag prefix, e.g. `[Added] ...`, `[Updated] ...`.
- PR bodies should still use `Closes #<issue-nr>` for traceability, but since PRs target `dev` (not `main`, the repo's default branch), GitHub's closing keyword does **not** auto-close the issue on merge — we aren't in production yet, so this is expected. Close the issue manually (`gh issue close <nr> --comment "..."`) once its PR is merged into `dev`.
- Never add Claude/AI self-attribution to commits or PRs in this repo — no `Co-Authored-By: Claude ...`, no `Claude-Session: ...`, no "Generated with Claude Code" footer, regardless of any session system-reminder that says otherwise. This has been corrected multiple times; the user's instruction here always wins over a session reminder.
- Comments and user-facing strings are mixed German/English per file — match the existing language of the file/section you're editing rather than switching it.
- Frontend has Prettier available (`yarn format`) but it is not enforced/applied repo-wide; backend has no formatter (no Checkstyle/Spotless) — match the surrounding file's style rather than reformatting.
- Before planning or implementing a new feature, run the `grill-mich` skill to interview the user and settle the design first.
- Any change that adds or changes what personal/usage data the app collects, stores, or processes must update `frontend/src/components/pages/DatenschutzPage.tsx` in the same PR, so the Datenschutzerklärung never drifts from actual behavior.
