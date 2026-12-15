//! Konfiguration aus Umgebungsvariablen.

use std::env;

use crate::{auth::AuthConfig, push::VapidConfig};

/// Port, falls `PORT` nicht gesetzt ist (wie beim Spring-Backend).
const DEFAULT_PORT: u16 = 8080;
/// Basis-URL der Clerk Backend API.
const CLERK_API_URL: &str = "https://api.clerk.com";
/// Kontakt, den der Push-Dienst bei Problemen nutzen darf (wie in Spring).
const DEFAULT_VAPID_SUBJECT: &str = "mailto:noreply@recur.app";

/// Alle Einstellungen des Backends.
#[derive(Debug)]
pub struct Config {
    /// Port des HTTP-Servers (`PORT`, Default 8080).
    pub port: u16,
    /// `postgres://`-URL der Datenbank (`DATABASE_URL`).
    pub database_url: String,
    /// Einstellungen der Token-Prüfung (`CLERK_*`).
    pub auth: AuthConfig,
    /// VAPID-Keys für Web-Push. `None`: Push und Erinnerungen sind aus.
    pub vapid: Option<VapidConfig>,
}

impl Config {
    /// Liest die Konfiguration aus der Prozess-Umgebung.
    ///
    /// Fehlt eine Pflichtvariable oder ist ein Wert ungültig, kommt eine
    /// Fehlermeldung zurück, mit der `main` den Start abbricht.
    pub fn from_env() -> Result<Self, String> {
        Self::from_lookup(|name| env::var(name).ok())
    }

    /// Wie [`Config::from_env`], aber mit frei wählbarer Quelle. So lässt sich
    /// die Logik testen, ohne die globale Umgebung zu verändern.
    ///
    /// `lookup` ist eine Closure (anonyme Funktion): Sie bekommt den Namen einer
    /// Variable und gibt `Some(wert)` oder `None` zurück.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let required = |name: &str| {
            lookup(name)
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
                .ok_or_else(|| format!("{name} ist nicht gesetzt"))
        };

        let port = match lookup("PORT") {
            Some(value) => value
                .parse::<u16>()
                .map_err(|e| format!("PORT '{value}' ist ungültig: {e}"))?,
            None => DEFAULT_PORT,
        };
        let authorized_parties: Vec<String> = required("CLERK_AUTHORIZED_PARTIES")?
            .split(',')
            .map(|party| party.trim().trim_end_matches('/').to_string())
            .filter(|party| !party.is_empty())
            .collect();
        if authorized_parties.is_empty() {
            return Err("CLERK_AUTHORIZED_PARTIES enthält keinen Eintrag".into());
        }

        // Beide Keys setzen oder keinen: Ein einzelner Key ist ein Konfigurationsfehler.
        let optional = |name: &str| {
            lookup(name)
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        };
        let vapid = match (optional("VAPID_PUBLIC_KEY"), optional("VAPID_PRIVATE_KEY")) {
            (Some(public_key), Some(private_key)) => Some(VapidConfig {
                public_key,
                private_key,
                subject: optional("VAPID_SUBJECT")
                    .unwrap_or_else(|| DEFAULT_VAPID_SUBJECT.to_string()),
            }),
            (None, None) => None,
            _ => {
                return Err(
                    "VAPID_PUBLIC_KEY und VAPID_PRIVATE_KEY müssen beide gesetzt sein".into(),
                );
            }
        };

        Ok(Self {
            port,
            vapid,
            database_url: required("DATABASE_URL")?,
            auth: AuthConfig {
                issuer: required("CLERK_ISSUER")?.trim_end_matches('/').to_string(),
                authorized_parties,
                secret_key: required("CLERK_SECRET_KEY")?,
                api_url: CLERK_API_URL.to_string(),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup(name: &str) -> Option<String> {
        Some(
            match name {
                "DATABASE_URL" => "postgres://x",
                "CLERK_ISSUER" => "https://clerk.example.com/",
                "CLERK_SECRET_KEY" => "sk_test",
                "CLERK_AUTHORIZED_PARTIES" => " http://localhost:3000 ,https://recur.example/ ",
                _ => return None,
            }
            .to_string(),
        )
    }

    #[test]
    fn parses_values_and_normalizes() {
        let config = Config::from_lookup(lookup).unwrap();
        assert_eq!(config.port, 8080);
        assert_eq!(config.auth.issuer, "https://clerk.example.com");
        assert_eq!(
            config.auth.authorized_parties,
            ["http://localhost:3000", "https://recur.example"]
        );
    }

    #[test]
    fn missing_required_variable_is_an_error() {
        let error = Config::from_lookup(|name| lookup(name).filter(|_| name != "CLERK_ISSUER"));
        assert_eq!(error.unwrap_err(), "CLERK_ISSUER ist nicht gesetzt");
    }

    #[test]
    fn vapid_is_optional_but_all_or_nothing() {
        assert!(Config::from_lookup(lookup).unwrap().vapid.is_none());

        let with = |names: &'static [&'static str]| {
            Config::from_lookup(move |name| {
                if names.contains(&name) {
                    Some("abc".into())
                } else {
                    lookup(name)
                }
            })
        };
        let both = with(&["VAPID_PUBLIC_KEY", "VAPID_PRIVATE_KEY"])
            .unwrap()
            .vapid
            .unwrap();
        assert_eq!(both.subject, "mailto:noreply@recur.app");
        assert_eq!(
            with(&["VAPID_PUBLIC_KEY"]).unwrap_err(),
            "VAPID_PUBLIC_KEY und VAPID_PRIVATE_KEY müssen beide gesetzt sein"
        );
        assert!(with(&["VAPID_PRIVATE_KEY", "VAPID_SUBJECT"]).is_err());
    }

    #[test]
    fn invalid_port_is_an_error() {
        let error = Config::from_lookup(|name| match name {
            "PORT" => Some("abc".into()),
            other => lookup(other),
        });
        assert!(error.unwrap_err().starts_with("PORT 'abc' ist ungültig"));
    }
}
