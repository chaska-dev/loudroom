//! OAuth2 flow over RPC: AUTHORIZE, token exchange, refresh and AUTHENTICATE.

use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::ipc::{RpcClient, RpcError, no_detail};
use crate::{
    credentials::{self, AppCredentials, Tokens},
    i18n::tr,
    voice::{SourceError, VoiceEvent},
};

const TOKEN_URL: &str = "https://discord.com/api/oauth2/token";
const REDIRECT_URI: &str = "http://localhost";
const SCOPES: [&str; 3] = ["rpc", "rpc.voice.read", "identify"];
/// The user has to accept a dialog inside Discord.
const CONSENT_TIMEOUT: Duration = Duration::from_secs(300);
const HTTP_TIMEOUT: Duration = Duration::from_secs(15);

pub struct Authenticator {
    app: AppCredentials,
    http: reqwest::Client,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: String,
    expires_in: u64,
}

#[derive(Debug, PartialEq, Eq)]
enum TokenError {
    /// Client ID or secret is wrong.
    InvalidClient,
    /// The code or refresh token was not accepted.
    Rejected(String),
    Temporary(String),
}

impl Authenticator {
    pub fn new(app: AppCredentials) -> Result<Self, SourceError> {
        let http = reqwest::Client::builder()
            .user_agent(concat!("loudroom/", env!("CARGO_PKG_VERSION")))
            .timeout(HTTP_TIMEOUT)
            .build()
            .map_err(|error| {
                SourceError::Fatal(tr!(
                    "No se pudo iniciar HTTP: {error}",
                    "Could not start HTTP: {error}",
                    "Não foi possível iniciar o HTTP: {error}"
                ))
            })?;
        Ok(Self { app, http })
    }

    pub fn client_id(&self) -> &str {
        &self.app.client_id
    }

    /// Authenticates the connection and returns the user's display name.
    pub async fn authenticate(
        &self,
        client: &mut RpcClient,
        events: &mpsc::Sender<VoiceEvent>,
    ) -> Result<String, SourceError> {
        if let Some(name) = self.authenticate_with_stored_tokens(client).await? {
            return Ok(name);
        }

        // A dropped receiver is noticed later, when the session starts.
        let _ = events.send(VoiceEvent::AuthorizationRequired).await;
        let code = self.authorize(client).await?;
        let tokens = self
            .request_tokens(&[
                ("grant_type", "authorization_code"),
                ("code", &code),
                ("redirect_uri", REDIRECT_URI),
            ])
            .await
            .map_err(|error| match error {
                TokenError::Rejected(detail) => SourceError::Fatal(tr!("Discord rechazó el código ({detail}). Revisa que {REDIRECT_URI} esté en OAuth2 > Redirecciones.", "Discord rejected the code ({detail}). Check that {REDIRECT_URI} is in OAuth2 > Redirects.", "O Discord recusou o código ({detail}). Verifique se {REDIRECT_URI} está em OAuth2 > Redirects."
                )),
                other => other.into(),
            })?;
        credentials::save_tokens(&tokens).map_err(storage_error)?;
        match send_authenticate(client, &tokens).await {
            Err(error @ RpcError::Api { .. }) => Err(SourceError::Fatal(error.to_string())),
            result => Ok(result?),
        }
    }

    /// Returns `None` when the user has to authorize the app again.
    async fn authenticate_with_stored_tokens(
        &self,
        client: &mut RpcClient,
    ) -> Result<Option<String>, SourceError> {
        let Some(mut tokens) = credentials::load_tokens().map_err(storage_error)? else {
            return Ok(None);
        };

        if tokens.is_fresh() {
            match send_authenticate(client, &tokens).await {
                Ok(name) => return Ok(Some(name)),
                Err(RpcError::Api { .. }) => {
                    // Persist it as expired, in case Discord also drops the connection.
                    tokens.expires_at = 0;
                    credentials::save_tokens(&tokens).map_err(storage_error)?;
                }
                Err(error) => return Err(error.into()),
            }
        }

        let refreshed = self
            .request_tokens(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", &tokens.refresh_token),
            ])
            .await;
        match refreshed {
            Ok(tokens) => {
                credentials::save_tokens(&tokens).map_err(storage_error)?;
                match send_authenticate(client, &tokens).await {
                    Ok(name) => return Ok(Some(name)),
                    Err(RpcError::Api { .. }) => {}
                    Err(error) => return Err(error.into()),
                }
            }
            Err(TokenError::Rejected(_)) => {}
            Err(error) => return Err(error.into()),
        }
        credentials::clear_tokens().map_err(storage_error)?;
        Ok(None)
    }

    async fn authorize(&self, client: &mut RpcClient) -> Result<String, SourceError> {
        let args = json!({ "client_id": self.app.client_id, "scopes": SCOPES });
        let data = client
            .request_with_timeout("AUTHORIZE", args, CONSENT_TIMEOUT)
            .await
            .map_err(|error| match error {
                RpcError::Api { message, .. } if message.contains("redirect_uri") => {
                    SourceError::Fatal(tr!("Falta la redirección. Agrega {REDIRECT_URI} en OAuth2 > Redirecciones y guarda los cambios.", "The redirect is missing. Add {REDIRECT_URI} in OAuth2 > Redirects and save the changes.", "Falta o redirecionamento. Adicione {REDIRECT_URI} em OAuth2 > Redirects e salve as alterações."
                    ))
                }
                RpcError::Api { .. } => SourceError::Fatal(tr!("{error}. Si no cancelaste la ventana, revisa que tu cuenta esté en Testers de la aplicación.", "{error}. If you did not cancel the window, check that your account is in the Testers of the application.", "{error}. Se você não cancelou a janela, verifique se sua conta está em Testers do aplicativo."
                )),
                // Do not reopen the dialog in a loop if nobody answers.
                RpcError::Timeout(_) => {
                    SourceError::Fatal(tr!("Nadie respondió a la autorización en Discord.", "Nobody answered the authorization in Discord.", "Ninguém respondeu à autorização no Discord."))
                }
                other => other.into(),
            })?;
        data["code"].as_str().map(str::to_owned).ok_or_else(|| {
            SourceError::Fatal(tr!(
                "Discord no devolvió el código OAuth2.",
                "Discord did not return the OAuth2 code.",
                "O Discord não devolveu o código OAuth2."
            ))
        })
    }

    async fn request_tokens(&self, grant: &[(&str, &str)]) -> Result<Tokens, TokenError> {
        let mut form = grant.to_vec();
        form.push(("client_id", &self.app.client_id));
        form.push(("client_secret", &self.app.client_secret));

        let temporary =
            |error: reqwest::Error| TokenError::Temporary(error.without_url().to_string());
        let response = self
            .http
            .post(TOKEN_URL)
            .form(&form)
            .send()
            .await
            .map_err(temporary)?;
        let status = response.status().as_u16();
        let body = response.bytes().await.map_err(temporary)?;
        parse_token_response(status, &body)
    }
}

fn parse_token_response(status: u16, body: &[u8]) -> Result<Tokens, TokenError> {
    if (200..300).contains(&status) {
        let response: TokenResponse = serde_json::from_slice(body).map_err(|_| {
            TokenError::Temporary(tr!(
                "respuesta de tokens inválida",
                "invalid token response",
                "resposta de tokens inválida"
            ))
        })?;
        return Ok(Tokens::new(
            response.access_token,
            response.refresh_token,
            response.expires_in,
        ));
    }
    // Only the OAuth2 error fields are reported, never the full body.
    let body: Value = serde_json::from_slice(body).unwrap_or_default();
    let error = body["error"].as_str();
    if error == Some("invalid_client") {
        return Err(TokenError::InvalidClient);
    }
    let detail = body["error_description"].as_str().or(error);
    let detail = detail.map_or_else(no_detail, Into::into);
    let detail = format!("HTTP {status}: {detail}");
    if status == 400 || status == 401 {
        Err(TokenError::Rejected(detail))
    } else {
        Err(TokenError::Temporary(detail))
    }
}

async fn send_authenticate(client: &mut RpcClient, tokens: &Tokens) -> Result<String, RpcError> {
    let args = json!({ "access_token": tokens.access_token });
    let data = client.request("AUTHENTICATE", args).await?;
    let user = &data["user"];
    Ok(user["global_name"]
        .as_str()
        .or_else(|| user["username"].as_str())
        .map_or_else(
            || {
                tr!(
                    "usuario desconocido",
                    "unknown user",
                    "usuário desconhecido"
                )
            },
            Into::into,
        ))
}

fn storage_error(error: keyring::Error) -> SourceError {
    SourceError::Fatal(tr!(
        "Error en el Administrador de credenciales: {error}",
        "Error in Credential Manager: {error}",
        "Erro no Gerenciador de Credenciais: {error}"
    ))
}

impl From<TokenError> for SourceError {
    fn from(error: TokenError) -> Self {
        match error {
            TokenError::InvalidClient => Self::Fatal(tr!(
                "Client ID o Client Secret incorrecto. Corrígelo en Ajustes.",
                "Wrong Client ID or Client Secret. Fix it in Settings.",
                "Client ID ou Client Secret incorreto. Corrija em Ajustes."
            )),
            TokenError::Rejected(detail) => Self::Fatal(tr!(
                "Discord rechazó los tokens: {detail}",
                "Discord rejected the tokens: {detail}",
                "O Discord recusou os tokens: {detail}"
            )),
            TokenError::Temporary(detail) => Self::Retry(tr!(
                "No se pudieron obtener los tokens: {detail}",
                "Could not get the tokens: {detail}",
                "Não foi possível obter os tokens: {detail}"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_token_responses() {
        let ok = br#"{"access_token":"a","refresh_token":"r","expires_in":604800}"#;
        assert!(parse_token_response(200, ok).is_ok_and(|tokens| tokens.is_fresh()));

        let error = |status, body: &str| parse_token_response(status, body.as_bytes()).err();
        assert_eq!(
            error(401, r#"{"error":"invalid_client"}"#),
            Some(TokenError::InvalidClient)
        );
        assert!(matches!(
            error(400, r#"{"error":"invalid_grant"}"#),
            Some(TokenError::Rejected(_))
        ));
        assert!(matches!(
            error(503, "unavailable"),
            Some(TokenError::Temporary(_))
        ));
    }
}
