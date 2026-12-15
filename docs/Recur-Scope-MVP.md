# Recur – Scope (MVP)
_Stand: 2026-12-15 · Entwurf, mit Leon im Brainstorming entstanden_

## Zweck
Recur ist ein Habit-Tracker für wiederkehrende Aufgaben mit Fortschritt pro Task. Es ersetzt Vikunja nicht, sondern deckt ab, was Vikunja nicht kann: echte Habits mit Rhythmus und Fortschritt, schlank und mobil.
Zielgruppe: öffentliches Produkt, einzelne Nutzer (persönliche Nutzung).

## Im MVP (Kern)
- Habits/Tasks mit Wiederholung (Frequenz) und Fortschritt (aus `task_completion`)
- Erinnerungen per Web-Push (Vorlauf pro Task, Standard im Account)
- Archiv
- Kalenderansicht
- Login mit Google oder E-Mail/Passwort, über einen gehosteten Auth-Dienst (Clerk)
- Web + PWA (installierbar auf dem Handy)
- Datenschutzerklärung, Impressum, AGB

## Später (Phase 2)
- Gruppen/Projekte mit geteilten Tasks (Code bleibt, wird nicht weiterentwickelt)
- Favoriten
- Gravatar, Profilbild-Upload (#251, #202)

## Gestrichen / pausiert
- Eigener E-Mail-Versand (Brevo, `EmailService`) für Verifizierung, Passwort-Reset und Benachrichtigungen: entfällt, Clerk versendet seine Mails (Bestätigung, Passwort-Reset) selbst; #126 wird irrelevant
- Eigener E-Mail/Passwort-Login im Backend und Konto-Verknüpfen (#236): entfällt, E-Mail/Passwort läuft über Clerk
- Desktop-App (Electron, `desktop/`)
- Design-Extras (#207 Thinking Orbs, #211 Glassmorphism, #123 Rebranding) bis nach MVP

## Offene Fragen
- Clerk: Das Rust-Backend prüft Clerk-Tokens (Bearer, kein JWT/Refresh/CSRF mehr). Prod braucht für eine Production-Instanz eine eigene Domain (dpdns.org problematisch), bis dahin läuft die Dev-Instanz.
- Domain für Prod
- Was passiert mit bestehenden Konten (LOCAL-Provider) bei Wechsel auf Clerk? (Stand #296 Etappe 3: Verknüpfung per verifizierter E-Mail beim ersten Login)
- Gruppen-Code: im Repo lassen oder per Feature-Flag ausblenden?
