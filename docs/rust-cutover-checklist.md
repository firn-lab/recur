# Rust-Backend: Checkliste vor dem Umstieg

Manuelle Prüfung im Browser, bevor das Spring-Backend ersetzt wird (#296, Etappe 8). Das Rust-Backend läuft dabei gegen eine Kopie der Dev-Datenbank, das Frontend mit Clerk.

## Vorbereitung

- [ ] `pg_dump -s` von Dev und Prod mit dem Schema nach den Rust-Migrationen vergleichen (Unterschiede erklären)
- [ ] Kopie der Dev-Datenbank anlegen, Rust-Backend dagegen starten (Migrationen laufen beim Start)
- [ ] Frontend mit `NEXT_PUBLIC_API_URL=/api` und `BACKEND_URL` auf das Rust-Backend starten
- [ ] `cargo test --test compare -- --ignored` läuft ohne unerwartete Unterschiede

## Anmeldung

- [ ] Anmelden mit Google
- [ ] Anmelden mit E-Mail und Passwort
- [ ] Bestehendes Konto (gleiche E-Mail) wird beim ersten Login verknüpft, alte Tasks sind sichtbar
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
- [ ] Zurück auf Spring ist möglich (Datenbank-Sicherung vor dem Umstieg vorhanden)
