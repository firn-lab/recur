//! Eigene Varianten der Axum-Extractors `Json`, `Path` und `Query`.
//!
//! Die Originale antworten bei einem Fehler mit einem Klartext. Diese hier
//! geben stattdessen den einheitlichen JSON-Fehler ([`AppError`]) zurück. Das
//! Derive-Makro `FromRequest` leitet sie von den Originalen ab, nur die
//! Rejection (der Fehlertyp) ist ausgetauscht.

use axum::extract::{FromRequest, FromRequestParts};

use crate::error::AppError;

/// Wie [`axum::Json`], Fehler als [`AppError`].
#[derive(FromRequest)]
#[from_request(via(axum::Json), rejection(AppError))]
pub struct AppJson<T>(pub T);

/// Wie [`axum::extract::Path`], Fehler als [`AppError`].
#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Path), rejection(AppError))]
pub struct AppPath<T>(pub T);

/// Wie [`axum::extract::Query`], Fehler als [`AppError`].
#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Query), rejection(AppError))]
pub struct AppQuery<T>(pub T);
