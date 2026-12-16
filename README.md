<p align="center">
  <img src="docs/assets/ritmo-icon.png" alt="Ritmo" width="112" height="112">
</p>

<h1 align="center">Ritmo</h1>

<p align="center"><b>Your habits, your way. A lean habit tracker for the phone, written in Rust and Next.js.</b></p>

<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024-b7410e?logo=rust&logoColor=white">
  <img alt="Next.js" src="https://img.shields.io/badge/Next.js-16-000000?logo=nextdotjs&logoColor=white">
  <img alt="Postgres" src="https://img.shields.io/badge/Postgres-16-4169e1?logo=postgresql&logoColor=white">
  <img alt="platform" src="https://img.shields.io/badge/platform-Web%20%7C%20PWA%20%7C%20Windows-555">
  <img alt="auth" src="https://img.shields.io/badge/auth-Clerk-6c47ff">
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#features">Features</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#roadmap">Roadmap</a>
</p>

<p align="center">
  <img src="docs/assets/ritmo-banner.png" alt="Ritmo: your habits, your way" width="800">
</p>

> [!NOTE]
> The app is called Ritmo. The repository, database and internal identifiers still say `recur`.

## Features

- Habits and one-off tasks with categories, frequencies, due dates and progress per interval.
- Web push reminders, with a lead time per account or per task.
- Calendar (month and week) and list views, archive.
- Sign-in with Clerk (Google). Light and dark theme.
- Installable as a PWA, plus a Windows desktop app.

## How it works

- `backend/` — Rust, Axum, sqlx (Postgres), Clerk token verification, web
  push. See [`backend/README.md`](backend/README.md).
- `frontend/` — React + TypeScript, Next.js (App Router), Formik + Yup,
  shadcn UI primitives. See [`frontend/README.md`](frontend/README.md).
- `database/` — Postgres via Docker.

See [`docs/architecture.md`](docs/architecture.md) for module layout, the
auth flow, and the frontend's atomic-design structure.

## Install

Prerequisites: Rust (stable), Node.js with `yarn`, Docker, a Clerk application.

1. **Database**: from the repo root,
   ```bash
   docker compose up -d db
   ```
   Postgres runs on host port **5436** (not 5432).

2. **Backend**: in `backend/`, copy `.env.example` to `.env` and fill in
   `DATABASE_URL` and the Clerk values (see
   [`backend/README.md`](backend/README.md) for the full list), then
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

Ritmo is installable as a Progressive Web App — after installing, it opens
full-screen from a home screen icon, no browser chrome, no app store.

**Android (Chrome)**: open the site, tap the **⋮** menu, then **Add to Home
screen** / **Install app**.

**iOS (Safari)**: open the site directly in Safari (not from a link
preview inside another app — Safari won't offer the install option
otherwise), tap the **Share** icon, then **Add to Home Screen**.

## Roadmap

Scope of the MVP: [`docs/Recur-Scope-MVP.md`](docs/Recur-Scope-MVP.md). Later: groups and shared tasks, favorites, profile pictures.
