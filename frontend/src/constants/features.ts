/**
 * Gruppen/Projekte mit geteilten Tasks sind Phase 2 (siehe docs/Recur-Scope-MVP.md).
 * Das Rust-Backend hat dafür keine Endpunkte. Solange `false`, lädt die App keine
 * Gruppen, blendet Navigation und Projekt-Auswahl aus und `/groups/**` ist eine
 * 404-Seite. Der Gruppen-Code bleibt im Repo; zum Einschalten genügt `true`.
 *
 * `as boolean` verhindert, dass TypeScript den Wert als Literal `false` behandelt
 * (sonst gälte der Code hinter der Prüfung als unerreichbar).
 */
export const GROUPS_ENABLED = false as boolean;
