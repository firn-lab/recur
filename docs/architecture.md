# Architecture

An overview of how Recur is put together, for contributors who don't want to
reverse-engineer it from the code. (Agent-facing conventions — commands,
known issues, style rules — live in `CLAUDE.md`; this doc is about how the
system fits together.)

## Overview

Three pieces, run independently: a Rust (Axum) API, a Next.js frontend, and
Postgres. Sign-in is handled by Clerk (hosted). The frontend never talks to
Postgres directly — everything goes through the API. See the root
[`README.md`](../README.md) for how to run them locally.

```
frontend (Next.js, :3000)  --/api-->  backend-rs (Rust/Axum, :8080)  -->  Postgres (:5436)
        |                                  |
        +---- Clerk (sign-in UI) ----------+---- Clerk (JWKS, Backend API)
```

## Backend

`backend-rs/` is a single Rust crate (library plus `main.rs`). The library
builds the Axum router (`lib.rs`), so integration tests can call it without
opening a port. Files are grouped by topic, not by layer: `tasks/` (handlers,
models, progress calculation, SQL), `users.rs`, `notification_settings.rs`,
`subscriptions.rs` + `push.rs` + `reminders.rs` (web push and scheduler),
`auth.rs` + `clerk.rs` (token verification, Clerk Backend API). See
[`backend-rs/README.md`](../backend-rs/README.md) for the full file table, env
vars and endpoints, and [`rust-einstieg.md`](rust-einstieg.md) for an
introduction to the Rust concepts used.

**Auth**: the frontend sends the Clerk session token as
`Authorization: Bearer <token>`. The `AuthUser` extractor verifies signature
(JWKS, RS256), issuer and authorized party, then resolves the Recur user by
`clerk_user_id`. There are no cookies and no CSRF handling. Every `task`
query is scoped to that user — there is no cross-user query path.

**Schema** is managed by sqlx migrations (`backend-rs/migrations/`), applied
at startup. The baseline is idempotent, so it also runs against the database
that Hibernate created before the Rust rewrite. SQL is checked at compile
time (`query!`, offline cache in `.sqlx/`).

## Frontend

Routing lives in `src/app/` (Next.js App Router — folder structure is the
URL structure). Those `page.tsx` files are thin wrappers only; the actual
page logic lives in `src/components/pages/`, which follows atomic design:

```
src/components/
├── atoms/       small, single-purpose building blocks
├── molecules/   a few atoms composed together
├── organisms/   larger self-contained sections
├── templates/   page-level layout, no real data
├── pages/       actual page implementations (what page.tsx renders)
├── ui/          shadcn primitives
├── auth/
└── error/
```

State is plain React Context (`AuthContext` on top of Clerk, `TasksContext`,
`GroupsContext`, `AddTaskContext`) — no Redux/Zustand. Forms use Formik +
Yup. All API calls go through the shared axios instance in
`src/services/api.ts`; domain types (`Task`, `TaskCategory`, ...) live
colocated in `src/services/taskService.ts`, not under `types/`.

## Where things go

One placement rule per folder, for new code. Known existing deviations are
called out as such rather than silently ignored.

### Frontend (`frontend/src/`)

| Folder | What belongs there |
| --- | --- |
| `types/` | Standalone type declarations with no logic that don't belong to a specific service (`auth.ts`, `notifications.ts`, `privacy.ts`). |
| `services/` | Axios calls against the backend API, plus that area's domain types/DTOs/enums (e.g. `Task`, `TaskCategory` in `taskService.ts`) — **known deviation**: domain types intentionally sit next to their service instead of in `types/`, tracked in #191. |
| `hooks/` | Reusable React hooks with state/effect logic shared by more than one component. |
| `schemas/` | Formik + Yup validation schemas for forms. |
| `constants/` | Static, unchanging values/option lists with no logic (dropdown options, links). |
| `lib/` | Thin wrappers around third-party libraries/UI conventions (shadcn's `cn()`, the toast wrapper, category styling maps). |
| `utils/` | Pure, stateless helper functions with no React or library dependency (date formatting, sorting, parsing). |
| `contexts/` | React Context providers for global client state (auth, tasks, groups, ...) — no Redux/Zustand. |
| `components/atoms/` | Smallest single-purpose UI building blocks with no business logic of their own. |
| `components/molecules/` | A handful of atoms composed into a reusable unit (form fields, dialogs, card building blocks). |
| `components/organisms/` | Larger self-contained sections combining several molecules/atoms, usually the ones that load data. |
| `components/templates/` | Page-level layout/grid only, no real data. |
| `components/pages/` | The actual page implementation rendered by the matching `page.tsx`. |
| `components/ui/` | shadcn/ui primitives — kept as generated, not hand-extended. |

### Backend (`backend-rs/`)

| Path | What belongs there |
| --- | --- |
| `src/lib.rs` | Router and shared `AppState`. New routes are registered here. |
| `src/<topic>.rs` / `src/<topic>/` | One module per topic (`users`, `tasks`, `push`, ...): handlers, types and SQL for that topic. |
| `src/error.rs` | `AppError` and the JSON error body. Handlers return `Result<_, AppError>`. |
| `src/extract.rs` | Extractors whose rejections are converted to `AppError`. |
| `migrations/` | sqlx migrations, applied at startup. Never edit an applied migration, add a new one. |
| `.sqlx/` | Offline cache for `query!`. Regenerate with `scripts/prepare-sqlx.sh` after changing queries or migrations. |
| `tests/` | Integration tests against a real Postgres (`#[sqlx::test]`) with a mock Clerk (`common/`). |

Every public item needs a doc comment (`#![warn(missing_docs)]`).

### Component subfolders (frontend)

Within `components/atoms/`, `components/molecules/`, and
`components/organisms/`, files are grouped one level deeper by theme,
without changing the atomic-design level itself:

- `form` (molecules only) — Formik-bound form fields.
- `dialog` / `dialogs` — modal dialogs (`molecules/dialog/` holds generic
  dialog primitives; `organisms/dialogs/` holds concrete feature dialogs).
- `sidebar` — sidebar navigation pieces.
- `task` — task-card/task-form building blocks.
- `auth` — login/signup (`organisms/auth/`) or auth-status/verification UI
  (`molecules/auth/`).
- `settings` (organisms only) — account/notification/privacy settings
  forms.
- `calendar` (organisms only) — calendar views.
- `loading` (atoms only) — loading-state indicators.

A component with no natural sibling (e.g. `AppBar`, `Empty`, `Pagination`)
stays flat at the folder root instead of getting a single-file subfolder.

## Auth flow

1. **Sign-in**: the frontend renders Clerk's `<SignIn/>` (Google or
   email/password). Clerk issues the session.
2. **API calls**: `services/api.ts` asks Clerk for a fresh session token and
   sends it as `Authorization: Bearer <token>`.
3. **First request of a user**: the backend verifies the token, finds no row
   with that `clerk_user_id`, and fetches the profile from the Clerk Backend
   API. A row with the same *verified* email gets the `clerk_user_id`
   (existing accounts are linked), otherwise a new user is created.
4. **Account deletion**: `DELETE /api/auth/me` removes the data in one
   database transaction, then the Clerk user. If Clerk fails the API answers
   503 and a retry finishes the job.

## Further reading

- [`backend-rs/README.md`](../backend-rs/README.md) — backend setup, env vars,
  endpoints, tests.
- [`docs/rust-einstieg.md`](rust-einstieg.md) — Rust concepts used in the backend.
- [`docs/rust-cutover-checklist.md`](rust-cutover-checklist.md) — checklist for
  switching from the Spring backend to Rust.
- [`frontend/README.md`](../frontend/README.md) — frontend setup, structure,
  scripts.
- [`docs/data-requests.md`](data-requests.md) — GDPR data access/deletion
  runbook.
- `CLAUDE.md` — agent-facing conventions, commands, and known issues.
