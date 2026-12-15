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
- Login nur mit Google, über einen gehosteten Auth-Dienst (Clerk, noch zu prüfen)
- Web + PWA (installierbar auf dem Handy)
- Datenschutzerklärung, Impressum, AGB

## Später (Phase 2)
- Gruppen/Projekte mit geteilten Tasks (Code bleibt, wird nicht weiterentwickelt)
- Favoriten
- Gravatar, Profilbild-Upload (#251, #202)

## Gestrichen / pausiert
- E-Mail-Versand (Verifizierung, Passwort-Reset, Benachrichtigungen): entfällt mit Google-only; #126 wird irrelevant
- E-Mail/Passwort-Login, Konto-Verknüpfen (#236)
- Desktop-App (Electron, `desktop/`)
- Design-Extras (#207 Thinking Orbs, #211 Glassmorphism, #123 Rebranding) bis nach MVP

## Offene Fragen
- Clerk: Spring-Backend muss Clerk-Tokens prüfen, Prod braucht eigene Domain (dpdns.org problematisch). Ersetzt es JWT/Refresh/CSRF aus #159/#160?
- Domain für Prod
- Was passiert mit bestehenden Konten (LOCAL-Provider) bei Wechsel auf Google-only/Clerk?
- Gruppen-Code: im Repo lassen oder per Feature-Flag ausblenden?
