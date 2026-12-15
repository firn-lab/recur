# Rust-Backend: Checkliste vor dem Umstieg

Manuelle Prüfung im Browser, bevor das Spring-Backend ersetzt wird (#296, Etappe 8). Das Rust-Backend läuft dabei gegen eine Kopie der Dev-Datenbank, das Frontend mit Clerk.

## Vorbereitung

- [x] `pg_dump -s` von Prod in eine Scratch-DB eingespielt (Dump vom 15.12.2026): Migrationen 0001 bis 0005 laufen durch. Dabei gefunden: Alt-Tabellen `task_archived_by`, `task_assignee`, `task_hidden_for` blockierten das Löschen von Tasks (Fremdschlüssel ohne Cascade), behoben mit Migration 0005 und Test
- [ ] Kopie der Dev-Datenbank anlegen, Rust-Backend dagegen starten (Migrationen laufen beim Start)
- [ ] Frontend mit `NEXT_PUBLIC_API_URL=/api` und `BACKEND_URL` auf das Rust-Backend starten
- [ ] Der Vergleichstest gegen Spring war grün (PR #307, bekannte Unterschiede im `backend-rs/README.md`)

## Anmeldung

- [ ] Anmelden mit Google
- [ ] Anmelden mit E-Mail und Passwort
- [ ] Bestehendes Konto (gleiche E-Mail) wird beim ersten Login verknüpft, alte Tasks sind sichtbar
- [ ] Vor dem Cutover: `SELECT email FROM data.app_user WHERE NOT email_verified;` prüfen (solche Konten können sich nicht anmelden, siehe «Alt-Nutzer»)
- [ ] Abmelden und wieder anmelden
- [ ] Geschützte Seite ohne Login führt zur Anmeldung

## Tasks

- [ ] Task anlegen (täglich, wöchentlich, einmalig)
- [ ] Validierungsfehler werden im Formular angezeigt
- [ ] Task bearbeiten, als Favorit markieren
- [ ] Heute abhaken und wieder zurücknehmen
- [ ] Vergangenen Tag in der Kalenderansicht nachtragen
- [ ] Zukunft und Tage vor der Erstellung lassen sich nicht abhaken
- [ ] Fortschritt stimmt mit der Erwartung überein (auch bei alten Tasks mit `amount_did`)
- [ ] Task archivieren, im Archiv ansehen, endgültig löschen
- [ ] Aktive Tasks lassen sich nicht löschen

## Konto und Einstellungen

- [ ] Profil (Name) ändern
- [ ] Erinnerungs-Vorlauf im Konto und pro Task ändern
- [ ] Konto löschen: Daten sind weg, Clerk-Konto ist gelöscht, erneute Anmeldung legt ein leeres Konto an

## Push

- [ ] Push-Schalter einschalten, Berechtigung im Browser erteilen
- [ ] Testerinnerung kommt an (Task mit Fälligkeit in Kürze, Vorlauf passend)
- [ ] Push-Schalter ausschalten, danach kommt nichts mehr
- [ ] Im Handy-PWA wiederholen

## Betrieb

- [ ] `/api/health` antwortet mit `UP`
- [ ] Docker-Image läuft mit den Env-Variablen aus `backend-rs/.env.example`
- [ ] Logs enthalten keine Fehler und keine Tokens
- [ ] Zurück auf Spring ist möglich (siehe Rollback unten)

## Ablauf auf dem Server (Komodo)

Voraussetzung: PR `feature/296-rust-rewrite` → `dev` ist gemerged und die Checkliste oben abgehakt.

1. Im Komodo-Stack `recur` die Variablen setzen: `DB_PASSWORD` (URL-kodiert, wenn Sonderzeichen), `PUBLIC_ORIGIN`, `CLERK_ISSUER`, `CLERK_SECRET_KEY`, `NEXT_PUBLIC_CLERK_PUBLISHABLE_KEY`, `VAPID_PUBLIC_KEY`, `VAPID_PRIVATE_KEY` (die bisherigen Keys weiterverwenden, sonst verlieren bestehende Push-Abos ihre Gültigkeit). Entfallen: `JWT_SECRET`, `GOOGLE_CLIENT_ID/SECRET`, `BREVO_API_KEY`, `MAIL_FROM`.
2. Im Clerk-Dashboard Apple und GitHub als Anmeldemethoden deaktivieren (Scope: Google und E-Mail/Passwort).
3. **Dump mit Daten** der Prod-DB ziehen und sicher ablegen: `pg_dump -Fc -h 127.0.0.1 -p 5481 -U postgres recur > recur-vor-rust.dump`.
4. `main` mit dem Cutover mergen. Das Webhook-Deploy baut Backend und Frontend neu. Das Rust-Backend migriert die DB beim Start.
5. `docker logs recur-backend` prüfen: Migrationen gelaufen, keine Fehler. `/api/health` antwortet mit `UP`.
6. Die Browser-Checkliste oben auf Prod durchgehen.

## Rollback

Wenn der Umstieg scheitert:

1. Stack stoppen.
2. DB aus dem Dump zurückspielen: `pg_restore --clean --if-exists -d recur recur-vor-rust.dump`.
3. Den Cutover-Merge auf `main` zurückdrehen (`git revert -m 1 <Merge-Commit>`), damit wieder Spring aus `backend/` gebaut wird. Die alten Komodo-Variablen (`JWT_SECRET`, `GOOGLE_*`) müssen dafür noch hinterlegt sein, deshalb erst nach erfolgreichem Betrieb löschen.

## Alt-Nutzer

Konten mit E-Mail/Passwort kennen ihr Passwort in Clerk noch nicht. Beim ersten Login nutzen sie «Passwort vergessen» oder Google mit derselben E-Mail. Das Konto wird per verifizierter E-Mail mit den bestehenden Daten verknüpft. Hat das alte Konto eine nie verifizierte E-Mail (`email_verified = false`), wird es nicht verknüpft. Der Login scheitert dann mit 409 («Ein Konto mit dieser E-Mail-Adresse existiert bereits»). Vor dem Cutover prüfen, ob es solche Zeilen gibt: `SELECT email FROM data.app_user WHERE NOT email_verified;`
