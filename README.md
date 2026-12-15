# Recur

**your habits, your way**

Recur is a full-stack habit/task tracker: a Rust (Axum) backend and a
React + TypeScript + Next.js frontend, backed by Postgres. Sign-in runs through
Clerk.

- Track personal habits and one-off tasks with categories, frequencies and
  due dates.
- Web push reminders for due tasks.
- Calendar (month/week) and list views, favorites, archiving.

## Repository

[github.com/lelelon225/recur](https://github.com/lelelon225/recur)

## Stack

- `backend-rs/` — Rust, Axum, sqlx (Postgres), Clerk token verification, web
  push. See [`backend-rs/README.md`](backend-rs/README.md).
- `frontend/` — React + TypeScript, Next.js (App Router), Formik + Yup,
  shadcn UI primitives. See [`frontend/README.md`](frontend/README.md).
- `database/` — Postgres via Docker.

See [`docs/architecture.md`](docs/architecture.md) for module layout, the
auth flow, and the frontend's atomic-design structure.

## Getting started

Prerequisites: Rust (stable), Node.js with `yarn`, Docker, a Clerk application.

1. **Database**: from the repo root,
   ```bash
   docker compose up -d db
   ```
   Postgres runs on host port **5436** (not 5432).

2. **Backend**: in `backend-rs/`, copy `.env.example` to `.env` and fill in
   `DATABASE_URL` and the Clerk values (see
   [`backend-rs/README.md`](backend-rs/README.md) for the full list), then
   ```bash
   cargo run
   ```
   Runs on [http://localhost:8080](http://localhost:8080).

3. **Frontend**: in `frontend/`, copy `.env.example` to `.env.local` and set
   `NEXT_PUBLIC_API_URL`, `NEXT_PUBLIC_CLERK_PUBLISHABLE_KEY` and
   `CLERK_SECRET_KEY`, then
   ```bash
   yarn install
   yarn dev
   ```
   Runs on [http://localhost:3000](http://localhost:3000).

On Windows, `./start-dev.ps1` starts Docker, the backend, and the frontend
together — but it runs `docker start recur`, so the container/stack named
`recur` must already exist (i.e. step 1 above must have been run at least
once before).

## Installing as an app (PWA)

Recur is installable as a Progressive Web App — after installing, it opens
full-screen from a home screen icon, no browser chrome, no app store.

**Android (Chrome)**: open the site, tap the **⋮** menu, then **Add to Home
screen** / **Install app**.

**iOS (Safari)**: open the site directly in Safari (not from a link
preview inside another app — Safari won't offer the install option
otherwise), tap the **Share** icon, then **Add to Home Screen**.
