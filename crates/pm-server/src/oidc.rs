//! OpenID Connect single sign-on. Optional and off by default: set
//! `PM_OIDC_ISSUER` and `PM_OIDC_CLIENT_ID` to enable. Implements the
//! authorization code flow with PKCE against any compliant provider
//! (Authentik, Keycloak, Pocket ID, Entra ID, …). Users are auto-provisioned
//! with `PM_OIDC_DEFAULT_ROLE` (default `viewer`) on first sign-in.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Redirect, Response};
use pm_core::{AppError, Result};
use pm_store::{auth as auth_store, members};
use serde::Deserialize;

use crate::auth::SESSION_COOKIE;
use crate::handlers::connection;
use crate::state::AppState;

#[derive(Clone)]
pub struct OidcConfig {
    pub issuer: String,
    pub client_id: String,
    pub client_secret: Option<String>,
    pub default_role: String,
    pub label: String,
}

impl OidcConfig {
    pub fn from_env() -> Option<Self> {
        let issuer = std::env::var("PM_OIDC_ISSUER")
            .ok()?
            .trim()
            .trim_end_matches('/')
            .to_string();
        let client_id = std::env::var("PM_OIDC_CLIENT_ID").ok()?.trim().to_string();
        if issuer.is_empty() || client_id.is_empty() {
            return None;
        }
        Some(Self {
            issuer,
            client_id,
            client_secret: std::env::var("PM_OIDC_CLIENT_SECRET")
                .ok()
                .filter(|value| !value.trim().is_empty()),
            default_role: std::env::var("PM_OIDC_DEFAULT_ROLE")
                .ok()
                .filter(|value| ["admin", "member", "viewer"].contains(&value.as_str()))
                .unwrap_or_else(|| "viewer".into()),
            label: std::env::var("PM_OIDC_LABEL").unwrap_or_else(|_| "SSO".into()),
        })
    }
}

#[derive(Clone, Deserialize)]
struct Discovery {
    authorization_endpoint: String,
    token_endpoint: String,
    jwks_uri: String,
}

#[derive(Deserialize)]
struct Jwks {
    keys: Vec<jsonwebtoken::jwk::Jwk>,
}

struct Pending {
    nonce: String,
    verifier: String,
    redirect_uri: String,
    created: Instant,
}

pub struct OidcState {
    pub config: Option<OidcConfig>,
    discovery: Mutex<Option<(String, Discovery)>>,
    pending: Mutex<HashMap<String, Pending>>,
}

impl Default for OidcState {
    fn default() -> Self {
        Self {
            config: OidcConfig::from_env(),
            discovery: Mutex::new(None),
            pending: Mutex::new(HashMap::new()),
        }
    }
}

impl OidcState {
    pub fn new() -> Self {
        Self::default()
    }

    fn require_config(&self) -> Result<&OidcConfig> {
        self.config
            .as_ref()
            .ok_or_else(|| AppError::NotFound("OIDC single sign-on is not configured".into()))
    }
}

fn client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|error| AppError::Internal(format!("oidc http client: {error}")))
}

async fn discovery(state: &OidcState) -> Result<Discovery> {
    let config = state.require_config()?;
    if let Some((issuer, cached)) = state.discovery.lock().expect("discovery lock").clone()
        && issuer == config.issuer
    {
        return Ok(cached);
    }
    let url = format!("{}/.well-known/openid-configuration", config.issuer);
    let found: Discovery = client()?
        .get(&url)
        .send()
        .await
        .map_err(|error| AppError::Internal(format!("oidc discovery: {error}")))?
        .error_for_status()
        .map_err(|error| AppError::Internal(format!("oidc discovery status: {error}")))?
        .json()
        .await
        .map_err(|error| AppError::Internal(format!("oidc discovery parse: {error}")))?;
    *state.discovery.lock().expect("discovery lock") = Some((config.issuer.clone(), found.clone()));
    Ok(found)
}

fn random_hex(bytes: usize) -> String {
    uuid::Uuid::new_v4()
        .simple()
        .to_string()
        .chars()
        .take(bytes * 2)
        .collect()
}

fn public_base(headers: &HeaderMap) -> String {
    let proto = headers
        .get("x-forwarded-proto")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("http")
        .split(',')
        .next()
        .unwrap_or("http")
        .trim()
        .to_string();
    let host = headers
        .get("x-forwarded-host")
        .or_else(|| headers.get(header::HOST))
        .and_then(|value| value.to_str().ok())
        .unwrap_or("localhost:8080")
        .split(',')
        .next()
        .unwrap_or("localhost:8080")
        .trim()
        .to_string();
    format!("{proto}://{host}")
}

fn pkce_challenge(verifier: &str) -> String {
    use sha2::Digest;
    let digest = sha2::Sha256::digest(verifier.as_bytes());
    base64_url(&digest)
}

fn base64_url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut output = String::new();
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let value = (b0 << 16) | (b1 << 8) | b2;
        output.push(ALPHABET[(value >> 18) as usize & 63] as char);
        output.push(ALPHABET[(value >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            output.push(ALPHABET[(value >> 6) as usize & 63] as char);
        }
        if chunk.len() > 2 {
            output.push(ALPHABET[value as usize & 63] as char);
        }
    }
    output
}

pub async fn config(State(state): State<Arc<AppState>>) -> Response {
    match &state.oidc.config {
        Some(config) => axum::Json(serde_json::json!({
            "enabled": true,
            "label": config.label,
        }))
        .into_response(),
        None => axum::Json(serde_json::json!({ "enabled": false })).into_response(),
    }
}

pub async fn login(State(app): State<Arc<AppState>>, headers: HeaderMap) -> Result<Response> {
    let state = &app.oidc;
    let config = state.require_config()?.clone();
    let discovery = discovery(state).await?;
    let redirect_uri = format!("{}/api/auth/oidc/callback", public_base(&headers));
    let auth_state = random_hex(16);
    let nonce = random_hex(16);
    let verifier = random_hex(32);
    state.pending.lock().expect("pending lock").insert(
        auth_state.clone(),
        Pending {
            nonce: nonce.clone(),
            verifier: verifier.clone(),
            redirect_uri: redirect_uri.clone(),
            created: Instant::now(),
        },
    );
    let challenge = pkce_challenge(&verifier);
    let url = format!(
        "{}?response_type=code&client_id={}&redirect_uri={}&scope=openid%20email%20profile&state={}&nonce={}&code_challenge={}&code_challenge_method=S256",
        discovery.authorization_endpoint,
        urlencode(&config.client_id),
        urlencode(&redirect_uri),
        auth_state,
        nonce,
        challenge,
    );
    Ok(Redirect::temporary(&url).into_response())
}

fn urlencode(value: &str) -> String {
    value
        .chars()
        .map(|ch| match ch {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' | '~' => ch.to_string(),
            _ => format!("%{:02X}", ch as u32),
        })
        .collect()
}

#[derive(Deserialize)]
pub struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

#[derive(Deserialize)]
struct TokenResponse {
    id_token: String,
}

#[derive(Deserialize)]
struct Claims {
    email: Option<String>,
    preferred_username: Option<String>,
    name: Option<String>,
    nonce: Option<String>,
}

fn html_error(message: &str) -> Response {
    (
        StatusCode::BAD_REQUEST,
        axum::response::Html(format!(
            "<!doctype html><title>Sign-in failed</title><body style=\"font-family:sans-serif;max-width:32rem;margin:4rem auto\"><h1>Sign-in failed</h1><p>{message}</p><p><a href=\"/\">Back to OpenPM</a></p></body>"
        )),
    )
        .into_response()
}

pub async fn callback(
    State(state): State<Arc<AppState>>,
    Query(query): Query<CallbackQuery>,
) -> Result<Response> {
    if let Some(error) = query.error {
        let detail = query.error_description.unwrap_or_default();
        return Ok(html_error(&format!("{error}: {detail}")));
    }
    let (code, callback_state) = match (query.code, query.state) {
        (Some(code), Some(state)) => (code, state),
        _ => return Ok(html_error("missing authorization code or state")),
    };
    let oidc_state = &state.oidc;
    let pending = {
        let mut pending = oidc_state.pending.lock().expect("pending lock");
        pending.retain(|_, entry| entry.created.elapsed() < Duration::from_secs(600));
        pending.remove(&callback_state)
    };
    let Some(pending) = pending else {
        return Ok(html_error("sign-in session expired or unknown; try again"));
    };
    let config = oidc_state.require_config()?.clone();
    let discovery = discovery(oidc_state).await?;

    let mut form = vec![
        ("grant_type", "authorization_code".to_string()),
        ("code", code),
        ("redirect_uri", pending.redirect_uri.clone()),
        ("client_id", config.client_id.clone()),
        ("code_verifier", pending.verifier.clone()),
    ];
    if let Some(secret) = &config.client_secret {
        form.push(("client_secret", secret.clone()));
    }
    let tokens: TokenResponse = client()?
        .post(&discovery.token_endpoint)
        .form(&form)
        .send()
        .await
        .map_err(|error| AppError::Internal(format!("oidc token exchange: {error}")))?
        .error_for_status()
        .map_err(|error| AppError::Internal(format!("oidc token exchange status: {error}")))?
        .json()
        .await
        .map_err(|error| AppError::Internal(format!("oidc token parse: {error}")))?;

    let claims = validate_id_token(&tokens.id_token, &config, &discovery).await?;
    if claims.nonce.as_deref() != Some(pending.nonce.as_str()) {
        return Ok(html_error("nonce mismatch; possible replayed sign-in"));
    }
    let Some(email) = claims
        .email
        .or(claims.preferred_username)
        .map(|value| value.trim().to_lowercase())
        .filter(|value| !value.is_empty())
    else {
        return Ok(html_error(
            "the identity provider did not return an email claim",
        ));
    };
    let display_name = claims
        .name
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| email.split('@').next().unwrap_or("user").to_string());

    let conn = connection(&state).await?;
    let user = match auth_store::find_stored_user_by_email(&conn, &email)?.map(|stored| stored.user)
    {
        Some(user) => user,
        None => {
            // Auto-provision: create the workspace member and login account
            // linked together, with an unusable random password (SSO-only).
            let member = members::create_member(
                &conn,
                "ws-default",
                &pm_core::CreateMemberRequest {
                    name: display_name.clone(),
                    email: email.clone(),
                    role: String::new(),
                    avatar_color: "#7c3aed".into(),
                    weekly_capacity: 40.0,
                },
            )?;
            let random_password = uuid::Uuid::new_v4().simple().to_string();
            let password_hash = bcrypt::hash(&random_password, bcrypt::DEFAULT_COST)
                .map_err(|error| AppError::Internal(format!("hash: {error}")))?;
            let user = auth_store::create_user(
                &conn,
                &display_name,
                &email,
                &password_hash,
                &config.default_role,
                Some(&member.id),
            )?;
            pm_store::workspaces::add_member(&conn, "ws-default", &user.id, &config.default_role)?;
            auth_store::record_auth_event(&conn, &email, "oidc.provisioned", &config.default_role)?;
            user
        }
    };
    auth_store::record_auth_event(&conn, &email, "oidc.login", "")?;
    let session = auth_store::create_session(&conn, &user.id)?;
    let cookie = format!(
        "{SESSION_COOKIE}={}; HttpOnly; Path=/; SameSite=Lax; Max-Age={}",
        session.token,
        30 * 24 * 60 * 60
    );
    let mut response = Redirect::temporary("/").into_response();
    response.headers_mut().insert(
        header::SET_COOKIE,
        axum::http::HeaderValue::from_str(&cookie)
            .map_err(|error| AppError::Internal(format!("cookie: {error}")))?,
    );
    Ok(response)
}

async fn validate_id_token(
    id_token: &str,
    config: &OidcConfig,
    discovery: &Discovery,
) -> Result<Claims> {
    let header = jsonwebtoken::decode_header(id_token)
        .map_err(|error| AppError::Unauthorized(format!("oidc id token header: {error}")))?;
    let jwks: Jwks = client()?
        .get(&discovery.jwks_uri)
        .send()
        .await
        .map_err(|error| AppError::Internal(format!("oidc jwks: {error}")))?
        .error_for_status()
        .map_err(|error| AppError::Internal(format!("oidc jwks status: {error}")))?
        .json()
        .await
        .map_err(|error| AppError::Internal(format!("oidc jwks parse: {error}")))?;
    let kid = header.kid.as_deref();
    let jwk = jwks
        .keys
        .iter()
        .find(|key| kid.is_none() || key.common.key_id.as_deref() == kid)
        .ok_or_else(|| AppError::Unauthorized("oidc signing key not found".into()))?;
    let key = jsonwebtoken::DecodingKey::from_jwk(jwk)
        .map_err(|error| AppError::Internal(format!("oidc jwk: {error}")))?;
    let mut validation = jsonwebtoken::Validation::new(header.alg);
    validation.set_issuer(&[config.issuer.as_str()]);
    validation.set_audience(&[config.client_id.as_str()]);
    let data = jsonwebtoken::decode::<Claims>(id_token, &key, &validation)
        .map_err(|error| AppError::Unauthorized(format!("oidc id token invalid: {error}")))?;
    Ok(data.claims)
}
