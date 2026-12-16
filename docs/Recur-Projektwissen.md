# Recur (Ritmo) – Projektwissen
_Stand: 2026-10-02 · Quelle: 74 Chats, 105 Code-Sessions_

## Ziel & Stand
- **Ritmo** (bis Dezember 2026 «Recur», Repo, Domain, DB, Container und interne Bezeichner heissen weiter Recur):  Webapp als Habit- und Task-Tracker für wiederkehrende Aufgaben mit Fortschritt pro Aufgabe, Favoriten, Archiv, Kalender, Projekten/Gruppen mit geteilten Tasks, Erinnerungen und Push-Benachrichtigungen. Eigenes Projekt von Leon, Repo-Package `ch.noseryoung.domain.recur`.
- **Verlauf:**
  - Juni/Juli 2026: React + MUI, Spring Boot, Postgres. Danach Umstieg auf shadcn/ui + Tailwind (ab 06.07.), Atomic-Design-Refactoring, Error Boundaries, Auth mit JWT + Google OAuth2 (10.07.), Docker-Setup.
  - Bis September: Frontend auf **Next.js** (App Router) umgestellt. Deployment auf dem eigenen Homeserver.
  - Ab 16.09.: Arbeit fast nur noch in Claude Code, issue-getrieben (GitHub-Issues #110 bis #258).
- **Umgesetzt (Auswahl):**
  - Auth: E-Mail-Verifizierung (#110), Passwort-Reset (#112), Refresh-Tokens mit Rotation (#159), Access-Token als HttpOnly-Cookie mit CSRF-Schutz (#160, Fixes #176/#179).
  - Mail: Versand über die Brevo-HTTP-API statt SMTP (#124).
  - PWA und Web-Push mit VAPID (#122, #102).
  - Mobile: Bottom-Nav und Settings (#157), Add-Task-Button in der AppBar statt FAB (#208), Fixes für den Pill-Sprung und die Safe-Area (#210, #214).
  - Layout: Sidebar gruppiert (#132), Base-Layout neu organisiert (#174), UX-Pass (#204).
  - Gruppen: Tasks nur für Admins editierbar (#137), Gruppen-Avatare (#131), archivierte Habits sind schreibgeschützt (#155).
  - Daten und Struktur: 3NF-Fix (Fortschritt wird aus `task_completion` abgeleitet, #161), Repo-Cleanup mit `docs/architecture.md` (#173/#188).
  - Backend nach Domänen umgebaut (#215).
  - Infrastruktur: GHA-Layer-Caching (#143), ngrok/`policy.yaml` entfernt (#158).
- **Zuletzt (27.09.–02.10.):**
  - Compose-Datei auf dem Server mit dem Repo synchronisiert (PR #238), Backups eingerichtet.
  - Hibernate-WARN behoben (PR #239), versehentlich getrackte `node_modules` entfernt (PR #249).
  - `www.recur.dpdns.org` lieferte 502: Der Cloudflare-Tunnel erreicht den Origin nicht, Ursache nicht geklärt. Für den Apex `recur.dpdns.org` fehlt ein DNS-Eintrag.
  - Letzter Deploy `coming-soon-v7`. Ob Prod eine Coming-Soon-Seite zeigt, ist unklar.
  - PR #258: Docker-Config auf dem geteilten self-hosted Runner isoliert.

## Stack & Architektur
- **Repo:** monorepo-artig, aber flach: `backend/`, `frontend/`, `database/`, `docs/`. Branches `main` (Prod) und `dev` (Integration), PRs gehen auf `dev`. Repo ursprünglich `lelelon225/recur`, dann `hebbie-labs/recur`, laut Projektangabe heute `firn-lab/recur`.
- **Frontend:**
  - Next.js App Router (`src/app`, Route Group `(app)` für geschützte Seiten, `src/proxy.ts` für die Proxy-Route `/api`), Build mit `output: "standalone"`.
  - React 19 + TypeScript, Yarn Classic 1.22. Für einmalige CLIs `npx`, kein `yarn dlx`.
  - Dev-Server `yarn dev` mit Turbopack auf Port 3000. Prüfen mit `yarn lint` und `yarn typecheck`.
  - UI: shadcn/ui mit `style: "base-nova"` (Base UI als Primitives), `baseColor: neutral`, lucide-Icons, Tokens in `globals.css`, `cn()` aus `src/lib/utils.ts`. Alias `@` → `src` muss auch in der Root-`tsconfig.json` stehen, sonst legt die shadcn-CLI einen echten `@`-Ordner an.
  - Bibliotheken: Formik + Yup, Sonner (Toasts, `showErrorToast`), `react-error-boundary`, PWA via `@ducanh2912/next-pwa`.
  - Struktur nach Atomic Design (`components/atoms|molecules|organisms|templates|pages`, `ui/` vendored), daneben `hooks/`, `constants/` (z.B. `taskOptions`), `services/` (`taskService.ts`, `authService.ts`), Contexts (`TasksContext`, `AuthContext`).
- **Backend (Rust/Axum, `backend/`, seit #296; das frühere Spring-Backend ist entfernt, die Historie liegt in Git):**
  - Axum 0.8, tokio, sqlx 0.9 mit `query!`-Makros und eingechecktem `.sqlx/`-Cache, Migrationen in `backend/migrations/` (laufen beim Start, die Baseline ist idempotent und läuft auch auf dem alten Hibernate-Schema).
  - Auth über Clerk: Bearer-Token (RS256, JWKS-Cache), `azp`-Prüfung, beim ersten Login Profil von der Clerk Backend API und Verknüpfung bestehender Konten per verifizierter E-Mail. Konto löschen: DB-Transaktion, danach Clerk-User.
  - Web-Push (`web-push-native`, VAPID) mit Scheduler als tokio-Task (alle 15 Minuten, Advisory-Lock). E-Mail-Versand gibt es nicht mehr.
  - Tabellen: `app_user`, `task`, `task_completion`, `task_reminder_override`, `notification_settings`, `push_subscription`, `notification_log`. Gruppen und Projekte sind im MVP nicht mehr im Backend.
  - Tests: Integrationstests mit Mock-Clerk und echtem Postgres (`cargo test`), siehe `backend/README.md`. Einstieg in Rust: `docs/rust-einstieg.md`.
- **Datenbank:** PostgreSQL 16 (alpine) im Docker-Container. Lokal auf Port 5436, DB `recur`, Schema `data`. Seed über `create.sql` und CSV mit `COPY`. Auf dem Server ist die Dev-DB nur unter `127.0.0.1:5480` erreichbar.
- **Lokal:** `docker compose up -d db`, dann `cargo run` in `backend/` (Port 8080) und `yarn dev`. `docker compose down -v` setzt die Volumes zurück.
- **Env-Variablen** (Werte in `backend/.env` bzw. im Komodo-Stack, nicht hier): Backend `DATABASE_URL`, `PORT`, `CLERK_ISSUER`, `CLERK_SECRET_KEY`, `CLERK_AUTHORIZED_PARTIES`, `VAPID_PUBLIC_KEY/PRIVATE_KEY` (je Umgebung ein eigenes Paar, leer = Push aus). Frontend `NEXT_PUBLIC_CLERK_PUBLISHABLE_KEY` (Build-Arg), `CLERK_SECRET_KEY`.
- **Deployment:**
  - `.github/workflows/deploy.yml`: Der `build`-Job läuft auf `ubuntu-latest` und pusht die Images nach GHCR. Die Jobs `deploy-dev`, `deploy-prod` und `deploy-www` laufen auf dem self-hosted Runner (`homelab`), den mehrere Repos teilen.
  - Push auf `dev` → dev-Umgebung, Tag `v*` bzw. `main` → prod.
  - Server-Checkout `/srv/recur` auf `dev`, Compose-Datei `/srv/recur/compose.deployment.yml` (vorher `/opt/recur/compose.yml`).
  - Homeserver: Debian 13, Docker 29, erreichbar per `ssh homeserver` und Tailscale, Cloudflare Tunnel (`cloudflared`), dev hinter Cloudflare Access.
  - Backups: `/srv/backups/backup.sh` läuft per Cron täglich um 03:00 und behält 7 Tage (Rotation über den Wochentag im Dateinamen). Gesichert werden `recur/db-dev`, `recur/config` und `homelab/config`. Ein Offsite-Backup mit rclone ist geplant (homelab-Repo).
- **Domains & Mail:** DNS bei Cloudflare. In Brevo ist die Domain `recur.dpdns.org` authentifiziert (TXT, DKIM `brevo1/2._domainkey`, CNAMEs für `mail`, `img.mail` und `r.mail`, alle «DNS only»). Mails mit `localhost`-Links bouncen bei Proton.
- **CI-Extras:** Claude-Code-Review-Action (`claude-code-review.yml`, `claude.yml`, Secret `CLAUDE_CODE_OAUTH_TOKEN`, läuft über Leons Claude-Abo).

## Entscheidungen & Konventionen
- **UI:** zuerst shadcn, wo eine Komponente fehlt Base UI direkt (z.B. Toolbar), sonst plain HTML + Tailwind. Nur Theme-Tokens verwenden und auf Kontrast achten. Nichts darf verdeckt oder unerreichbar sein (z.B. hinter dem FAB). MUI wurde vollständig entfernt.
- **Komponenten:** Props-Type heisst immer `<Komponente>Props`. Shadcn-Props über `React.ComponentProps<typeof X>`. `FormSelector` hat `variant: "category" | "frequency"` (Pflicht-Union statt Boolean).
- **Imports:** im gleichen Ordner relativ (`./X`), sonst über `@/`. Listener und Logik gehören in Hooks. Die API-Base-URL kommt aus einer Env-Variable.
- **Fortschritt:** zählt über die ganze Spanne, nicht über die verstrichene Zeit (z.B. 10 Tage täglich → jeder Haken +10 %). Er wird aus `task_completion` beim Lesen berechnet und im UI auf höchstens 100 begrenzt. Dedizierte +/−-Buttons statt Klick auf die ganze Card (#136, Teil von #148).
- **Auth:** zuerst Bearer-Token in localStorage. Verworfen wegen XSS-Risiko, ersetzt durch HttpOnly-Cookies mit CSRF-Schutz und Refresh-Tokens. Auth-Cookies gelten als strictly necessary, ein Cookie-Banner braucht es erst mit Analytics (#99, wontfix).
- **Mobile:** PWA statt React Native/Capacitor/App-Store. Gründe: kostenlos (keine Store-Gebühren), kein Store-Review, kein Repo-Umbau. Auf Mobile Bottom-Nav, die Sidebar bleibt für Desktop und Tablet.
- **Mail:** Brevo bleibt der Anbieter. Die HTTP-API wurde gewählt, weil die SMTP-IP-Prüfung mit der dynamischen Home-IP immer wieder Alarm schlägt. Self-hosted Mail wurde wegen fehlender Sende-Reputation verworfen. E-Mail-Benachrichtigungen sind vorläufig deaktiviert, Erinnerungen werden pro Task eingestellt.
- **Gruppenrechte:** Nur der Ersteller (`group.createdBy`) bearbeitet die Inhalte. Mitglieder setzen nur Eigenes: Favorit, Archiv, Fortschritt, Erinnerungsvorlauf.
- **Pagination** statt Infinite Scroll. Geplant ist ein einfacheres «Mehr anzeigen» (#182).
- **Workflow mit Claude:**
  - Neue Features zuerst per `grill-mich`-Interview klären (Repo-`CLAUDE.md`), danach planen und umsetzen.
  - Commits und PRs ohne jede Claude-Attribution. Das hat Leon mehrfach betont, es steht im Repo-`CLAUDE.md` (#152) und wird durch globale Hooks erzwungen.
  - Nie mergen oder approven. `backend/gradlew`-Mode-Änderungen nie committen.
  - PR-Texte auf Deutsch. `Closes #n` schliesst Issues nur beim Merge in `main`, deshalb Issues nach dem Merge in `dev` von Hand schliessen.
- **Branches:** heute `feature/<nr>-slug`, `bugfix/<nr>-slug`, `hotfix/...` (früher `feat/...`, `fix/...`).
- **Commit-Format uneinheitlich:** früher `[Fixed] … (#155)`, zuletzt Conventional Commits (`fix(ci): …`) auf Leons ausdrücklichen Wunsch. Global gilt eigentlich `[Tag] Message` ohne Issue-Nummer (unklar, was aktuell gilt).
- **Vorlieben von Leon:**
  - immer die ganzen korrigierten Dateien mit Dateinamen
  - nur das tun, was er verlangt, kein Umbauen über den Auftrag hinaus
  - Hochdeutsch, kein Schweizerdeutsch
  - Fragen zum Abhaken stellen statt raten
  - aktiv vorschlagen, was sich atomisieren lässt
  - eine fehlende shadcn-Quelle bei ihm anfragen, statt Exports zu raten
- **Wiederkehrender Bug:** Das Sorter-Dropdown wird breiter als sein Trigger (#54, #139, #162). Steht als Known Issue im `CLAUDE.md`: Jede Änderung daran im Browser visuell prüfen.
- Bei Strukturänderungen `CLAUDE.md` mitziehen. `graphify-out/` im Repo nach Umbauten neu erzeugen.

## Scope (MVP, Stand 2026-12-15)
- **Zweck:** Habit-Tracker für wiederkehrende Aufgaben mit Fortschritt, schlank und mobil, öffentliches Produkt für einzelne Nutzer. Abgrenzung zu Vikunja: echte Habits mit Rhythmus und Fortschritt.
- **Im MVP:** Habits mit Fortschritt, Web-Push-Erinnerungen, Archiv, Kalender, Login mit Google oder E-Mail/Passwort über Clerk, Web + PWA, Legal-Seiten.
- **Später:** Gruppen/Projekte, Favoriten, Gravatar und Profilbild-Upload.
- **Gestrichen:** eigener E-Mail-Versand (Clerk versendet seine Mails selbst), eigener E-Mail/Passwort-Login im Backend (läuft über Clerk), Konto-Verknüpfen (#236), Desktop-App.
- **Offen:** Prod-Domain für eine Clerk-Production-Instanz (Prod nutzt vorerst die Dev-Instanz). Bestehende LOCAL-Konten werden beim ersten Login per verifizierter E-Mail verknüpft, das Passwort setzen sie über Clerk neu. Details: `docs/Recur-Scope-MVP.md`.

## Offene Punkte
- Rust-Rewrite des Backends (Axum, Code ausführlich dokumentiert, da Leon wenig Rust-Erfahrung hat). Issue im Entwurf. Offen: Clerk-Token-Prüfung, sqlx vs. SeaORM, Datenmigration. Nach dem Cutover Stack-Abschnitt und `CLAUDE.md` anpassen.
- `www.recur.dpdns.org` 502 und fehlender Apex-DNS-Eintrag für `recur.dpdns.org`. Unklar, ob Prod eine Coming-Soon-Seite ausliefert.
- PR #258 (Runner-Docker-Config) offen. Risiko: Liegt `docker compose` unter `~/.docker/cli-plugins`, findet der Runner es nicht mehr.
- #236: Account-Flow nach `docs/AccountFlowChart.drawio` umstellen (Sicherheitslücke beim Verknüpfen von OAuth- und lokalen Konten).
- #235: Sidebar und Legal-Pages ans mobile Design anpassen.
- #207: `thinking-orbs` einbauen.
- #211: Glassmorphism auf weitere Elemente.
- #214: Pill und Safe-Area auf echtem Gerät prüfen.
- #145: Loading-State bei abgelaufener Session (Stand unklar, eventuell mit #204 erledigt).
- #153: Overdue-Markierung, nachträgliches Abhaken vergangener Tage, einzelne Häkchen entfernen.
- #167/#169: Notification-Inhalte, Icons und Name in allen Browsern, Self-Notification-Bug.
- #123: Corporate Design und eventuelles Rebranding. Ein Name ist nicht entschieden, die Domain recur.com ist zu teuer. Ideen: Keystone, Kindling, iterra, recurra. Der lokale Branch dazu ist ungemergt.
- #219 Auth-Domain und Abschluss von #215 prüfen. Settings-Zuordnung (Privacy unter auth oder eigene Domäne) weicht vom Issue ab.
- Restliche `columnDefinition = "boolean default …"` in `Project`, `User`, `UserPrivacySettings`, `Task` können dieselbe Hibernate-WARN auslösen.
- Offsite-Backup mit rclone einrichten, die Prod-DB fehlt im Backup, solange `recur-db-prod` nicht läuft.
- Login mit GitHub (Branch `feature/199-login-or-register-with-github`, nie als PR).
- Doppelte Deploy-Topologie (`docker-compose.yml` vs. `compose.deployment.yml`).

## Links
- https://github.com/hebbie-labs/recur (früher https://github.com/lelelon225/recur)
- https://github.com/hebbie-labs/homelab
- https://dev.recur.dpdns.org · https://www.recur.dpdns.org · recur.dpdns.org
- ghcr.io/lelelon225/recur-backend (GHCR-Image, Owner nach dem Transfer geändert)
- https://app.brevo.com/settings/keys/smtp (Brevo-Settings)
- https://www.shadcn.io/components/dock/menu-dock (Community-Registry, Mobile-Dock)
- https://github.com/apps/claude (Claude-GitHub-App)
- https://adoptium.net/de/temurin/releases/?version=17

## Branding (16.12.2026)
- Sichtbarer App-Name ist «Ritmo». Umbenannt: Crate/Binary `ritmo-backend`, CI-Image-Tag `ritmo-backend`, Desktop `productName`/Installer `Ritmo-Setup-*`, READMEs, Fehlermeldung beim Konto-Löschen.
- Bewusst unverändert: Repo, Ordner, Postgres-DB/User `recur`, Compose-Container und Volumes, Domain `recur.dpdns.org`, Desktop `appId` und `recur://`-Protokoll (Auto-Update, Deep Links). Homelab (Komodo-Stack, Container, Volumes, Backups) separat, Volumes nie einfach umbenennen.
