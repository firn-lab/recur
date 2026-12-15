//! Versand von Web-Push-Nachrichten (RFC 8030 Push, RFC 8291 Verschlüsselung,
//! RFC 8292 VAPID). Spring: `PushNotificationService`.
//!
//! Die Crate `web-push-native` baut nur die verschlüsselte, mit VAPID signierte
//! Anfrage (`http::Request`). Den Versand übernimmt `reqwest`.

use std::time::Duration;

use axum::http::Uri;
use base64ct::{Base64UrlUnpadded, Encoding};
use reqwest::redirect::Policy;
use web_push_native::{
    Auth, WebPushBuilder,
    jwt_simple::algorithms::{ECDSAP256PublicKeyLike, ES256KeyPair},
    p256::PublicKey,
};

/// Wie lange ein Push-Dienst höchstens auf eine Antwort warten darf.
const SEND_TIMEOUT: Duration = Duration::from_secs(10);

/// Hosts, die als Push-Dienst erlaubt sind (exakt).
const ALLOWED_HOSTS: [&str; 3] = [
    "fcm.googleapis.com",
    "web.push.apple.com",
    "updates.push.services.mozilla.com",
];

/// Hosts, die als Push-Dienst erlaubt sind (Endung, jeweils mit führendem Punkt).
const ALLOWED_SUFFIXES: [&str; 3] = [
    ".push.services.mozilla.com",
    ".push.apple.com",
    ".notify.windows.com",
];

/// Die VAPID-Einstellungen aus der Umgebung.
#[derive(Debug, Clone)]
pub struct VapidConfig {
    /// Öffentlicher Schlüssel (base64url, unkomprimierter P-256-Punkt). Ihn bekommt der Browser.
    pub public_key: String,
    /// Privater Schlüssel (base64url, 32 Byte). Er signiert jede Anfrage.
    pub private_key: String,
    /// Kontakt des Betreibers, z. B. `mailto:...`. Der Push-Dienst darf ihn bei Problemen nutzen.
    pub subject: String,
}

/// Welche Endpoints als Ziel erlaubt sind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointPolicy {
    /// Nur `https` und die bekannten Push-Dienste (Schutz vor SSRF).
    KnownServices,
    /// Alles ausser Userinfo, auch `http` und `localhost`. Nur für Tests mit einem lokalen Mock.
    AnyForTests,
}

/// Eine Browser-Subscription (so, wie sie in `push_subscription` steht).
#[derive(Debug, Clone)]
pub struct Subscription {
    /// URL des Push-Dienstes für genau dieses Gerät.
    pub endpoint: String,
    /// Öffentlicher Schlüssel des Browsers (base64url, 65 Byte).
    pub p256dh: String,
    /// Authentifizierungs-Geheimnis des Browsers (base64url, 16 Byte).
    pub auth: String,
}

/// Ergebnis eines Versandversuchs.
#[derive(Debug, PartialEq, Eq)]
pub enum SendOutcome {
    /// Der Push-Dienst hat die Nachricht angenommen.
    Delivered,
    /// Die Subscription ist ungültig oder widerrufen (404/410): Sie sollte gelöscht werden.
    Gone,
    /// Anderer Fehler (Netzwerk, Dienst, Schlüssel). Wurde geloggt, nicht endgültig.
    Failed,
}

/// Signiert und sendet Push-Nachrichten. Wird einmal gebaut und geteilt.
pub struct PushService {
    key_pair: ES256KeyPair,
    public_key: String,
    subject: String,
    http: reqwest::Client,
    policy: EndpointPolicy,
}

impl PushService {
    /// Baut den Service aus den VAPID-Einstellungen.
    ///
    /// Prüft, dass der private Schlüssel gültig ist und zum öffentlichen passt:
    /// Sonst würde der Browser die Subscription mit einem Schlüssel anlegen, mit
    /// dem unsere Signatur später abgelehnt wird.
    pub fn new(config: &VapidConfig, policy: EndpointPolicy) -> Result<Self, String> {
        let private = Base64UrlUnpadded::decode_vec(config.private_key.trim_end_matches('='))
            .map_err(|_| "VAPID_PRIVATE_KEY ist kein gültiges base64url".to_string())?;
        let key_pair = ES256KeyPair::from_bytes(&private)
            .map_err(|_| "VAPID_PRIVATE_KEY ist kein gültiger P-256-Schlüssel".to_string())?;

        let derived = Base64UrlUnpadded::encode_string(
            &key_pair.public_key().public_key().to_bytes_uncompressed(),
        );
        let configured = config.public_key.trim_end_matches('=');
        if derived != configured {
            return Err("VAPID_PUBLIC_KEY passt nicht zu VAPID_PRIVATE_KEY".into());
        }

        // Keine Weiterleitungen: Sonst könnte ein erlaubter Host auf ein internes Ziel umleiten.
        let http = reqwest::Client::builder()
            .redirect(Policy::none())
            .build()
            .map_err(|error| format!("HTTP-Client konnte nicht gebaut werden: {error}"))?;

        Ok(Self {
            key_pair,
            public_key: derived,
            subject: config.subject.clone(),
            http,
            policy,
        })
    }

    /// Der öffentliche Schlüssel, den das Frontend für `pushManager.subscribe` braucht.
    pub fn public_key(&self) -> &str {
        &self.public_key
    }

    /// Prüft einen Endpoint und gibt ihn als `Uri` zurück (siehe [`EndpointPolicy`]).
    pub fn check_endpoint(&self, endpoint: &str) -> Result<Uri, &'static str> {
        let uri: Uri = endpoint.parse().map_err(|_| "Ungültiger Endpoint")?;
        if uri.authority().is_none_or(|a| a.as_str().contains('@')) {
            return Err("Ungültiger Endpoint");
        }
        if self.policy == EndpointPolicy::AnyForTests {
            return Ok(uri);
        }
        let host = uri.host().unwrap_or_default().to_ascii_lowercase();
        let allowed = ALLOWED_HOSTS.contains(&host.as_str())
            || ALLOWED_SUFFIXES.iter().any(|suffix| host.ends_with(suffix));
        let standard_port = uri.port_u16().is_none_or(|port| port == 443);
        if uri.scheme_str() != Some("https") || !allowed || !standard_port {
            return Err("Dieser Push-Dienst wird nicht unterstützt");
        }
        Ok(uri)
    }

    /// Verschlüsselt `payload` für die Subscription und sendet sie.
    ///
    /// Fehler werden geloggt und als [`SendOutcome::Failed`] gemeldet, damit ein
    /// einzelnes Gerät nie den Scheduler-Lauf abbricht.
    pub async fn send(&self, subscription: &Subscription, payload: &str) -> SendOutcome {
        match self.try_send(subscription, payload).await {
            Ok(outcome) => outcome,
            Err(error) => {
                tracing::error!("Push an {} fehlgeschlagen: {error}", subscription.endpoint);
                SendOutcome::Failed
            }
        }
    }

    /// Wie [`PushService::send`], aber mit Fehlern als Text.
    async fn try_send(
        &self,
        subscription: &Subscription,
        payload: &str,
    ) -> Result<SendOutcome, String> {
        // Auch beim Senden prüfen: Die Zeile kann aus einer Zeit vor der Prüfung stammen.
        let endpoint = self.check_endpoint(&subscription.endpoint)?;
        let (public, auth) = decode_keys(&subscription.p256dh, &subscription.auth)?;

        let request = WebPushBuilder::new(endpoint, public, auth)
            .with_vapid(&self.key_pair, &self.subject)
            .build(payload)
            .map_err(|error| format!("Verschlüsselung/Signatur: {error}"))?;
        let request = reqwest::Request::try_from(request).map_err(|error| error.to_string())?;

        let response = tokio::time::timeout(SEND_TIMEOUT, self.http.execute(request))
            .await
            .map_err(|_| "Zeitüberschreitung".to_string())?
            .map_err(|error| error.to_string())?;
        let status = response.status();
        Ok(if status.is_success() {
            SendOutcome::Delivered
        } else if status == reqwest::StatusCode::NOT_FOUND || status == reqwest::StatusCode::GONE {
            SendOutcome::Gone
        } else {
            tracing::error!(
                "Push-Dienst antwortete mit {status} für {}",
                subscription.endpoint
            );
            SendOutcome::Failed
        })
    }
}

/// Dekodiert die Schlüssel einer Subscription (`p256dh`: 65 Byte, `auth`: 16 Byte).
pub fn decode_keys(p256dh: &str, auth: &str) -> Result<(PublicKey, Auth), &'static str> {
    let public = Base64UrlUnpadded::decode_vec(p256dh.trim_end_matches('='))
        .ok()
        .and_then(|bytes| PublicKey::from_sec1_bytes(&bytes).ok())
        .ok_or("Ungültiger p256dh-Schlüssel")?;
    let auth = Base64UrlUnpadded::decode_vec(auth.trim_end_matches('='))
        .ok()
        .and_then(|bytes| Auth::try_from(bytes.as_slice()).ok())
        .ok_or("Ungültiger auth-Schlüssel")?;
    Ok((public, auth))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service(policy: EndpointPolicy) -> PushService {
        let pair = ES256KeyPair::generate();
        let config = VapidConfig {
            public_key: Base64UrlUnpadded::encode_string(
                &pair.public_key().public_key().to_bytes_uncompressed(),
            ),
            private_key: Base64UrlUnpadded::encode_string(&pair.to_bytes()),
            subject: "mailto:test@example.com".into(),
        };
        PushService::new(&config, policy).unwrap()
    }

    #[test]
    fn endpoint_policy_allows_only_known_push_services_over_https() {
        let push = service(EndpointPolicy::KnownServices);
        for ok in [
            "https://fcm.googleapis.com/fcm/send/abc",
            "https://updates.push.services.mozilla.com/wpush/v2/abc",
            "https://web.push.apple.com/abc",
            "https://wns2-par02p.notify.windows.com/w/?token=abc",
            "https://FCM.GOOGLEAPIS.COM:443/x",
        ] {
            assert!(push.check_endpoint(ok).is_ok(), "{ok}");
        }
        for bad in [
            "http://fcm.googleapis.com/x",
            "https://localhost:8080/api/auth/me",
            "https://127.0.0.1/x",
            "https://evil.example/fcm.googleapis.com",
            "https://fcm.googleapis.com.evil.example/x",
            "https://evilnotify.windows.com/x",
            "https://fcm.googleapis.com:8443/x",
            "https://user@fcm.googleapis.com/x",
            "/relativ",
            "kein uri",
        ] {
            assert!(push.check_endpoint(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn rejects_keys_that_do_not_match() {
        let pair = ES256KeyPair::generate();
        let other = ES256KeyPair::generate();
        let config = VapidConfig {
            public_key: Base64UrlUnpadded::encode_string(
                &other.public_key().public_key().to_bytes_uncompressed(),
            ),
            private_key: Base64UrlUnpadded::encode_string(&pair.to_bytes()),
            subject: "mailto:test@example.com".into(),
        };
        assert_eq!(
            PushService::new(&config, EndpointPolicy::KnownServices)
                .err()
                .as_deref(),
            Some("VAPID_PUBLIC_KEY passt nicht zu VAPID_PRIVATE_KEY")
        );
        let garbage = VapidConfig {
            private_key: "###".into(),
            ..config
        };
        assert!(PushService::new(&garbage, EndpointPolicy::KnownServices).is_err());
    }

    #[test]
    fn subscription_keys_are_validated() {
        assert!(decode_keys("nope", "nope").is_err());
        // 65-Byte-Punkt und 16-Byte-Auth aus dem Beispiel der Crate.
        let p256dh = "BLn9b-VR0ca83knDNZ32dCHGyjJp-1riX9ZTN40MqV8K_LpQmLqxC_DoHvqvFXO_nGdAB4W9dogZb_sM-uV4JbY";
        assert!(decode_keys(p256dh, "_ordMnz7uTCmrpBTeUV4Bw").is_ok());
        assert!(decode_keys(p256dh, "kurz").is_err());
    }
}
