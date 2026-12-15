# Handling data access / deletion requests

Internal runbook backing the promises made in [`/datenschutz`](../frontend/src/components/pages/DatenschutzPage.tsx):
personal data is deleted within 30 days of a request, and users can request access to
or portability of their data "by contacting us". There is a self-service account deletion in the app, but no export
button (acceptable for manual fulfillment per issue #61) — this doc is the
actual process behind that promise.

Requests come in by email to the contact address listed in the Datenschutzerklärung/Impressum
(`leonhebeisen@proton.me`).

## 1. Verify the request

- Confirm the request comes from the email address associated with the account
  (`app_user.email`), or ask the requester to confirm it if they wrote from a different address.
- Note the request date — the 30-day deletion SLA counts from here.

## 2. Deletion requests

A user's data lives across these tables (see `backend-rs/migrations/0001_baseline.sql`):

- `app_user` — the account itself (email, name, `clerk_user_id`). Passwords live at Clerk, not in the database.
- `task` — owned by the user, with child rows in `task_completion`, `task_reminder_override` and `notification_log`.
- `notification_settings`, `push_subscription` — per-user settings and push devices.
- Clerk — the user also exists in the Clerk dashboard (delete it there too, unless the user deleted the account in the app, which does both).

Steps:

1. Identify the user's `app_user.id` (by email) via the database or an authenticated admin query.
2. Delete the child rows of the user's tasks (`task_completion`, `task_reminder_override`, `notification_log`), then the `task` rows.
3. Delete the `app_user` row itself (settings, push subscriptions and the rest cascade via foreign keys, see migration `0004`), then the Clerk user.

Users can also delete their account themselves under Settings, which does all of the above in one step. Prefer pointing the requester there.
4. Reply to the requester confirming deletion is complete.
5. Do this within 30 days of the request (step 1) to keep the Datenschutz promise accurate.

There is currently no admin UI or script for this — it's a manual SQL operation against
the Postgres database (see `database/` / `docker-compose.yml` for connection details).
If this becomes a recurring request, consider building an admin endpoint or script instead
of repeating manual SQL.

## 3. Access / portability requests

1. Query the tables above for all rows owned by the requester's `app_user.id`.
2. Export as JSON or CSV and send it to the verified email address from step 1.

## 4. Log the request

Keep a short record (requester email, request date, type, completion date) so there's
evidence the 30-day SLA is actually being met if ever challenged. A simple entry in this
file's history (via git) or a private note is enough at current volume — revisit if
request volume grows.
