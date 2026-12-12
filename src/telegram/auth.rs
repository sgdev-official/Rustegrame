//! Telegram authentication state machine.
//!
//! Rustegrams deliberately keeps this small: it supports the normal user
//! login flow (phone -> OTP -> optional 2FA password) and reuses a persistent
//! SQLite session so the expensive login only happens once.

use grammers_client::client::{LoginToken, PasswordToken};
use grammers_client::{Client, SignInError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthState {
    /// No API credentials saved, or no phone number submitted yet.
    NeedsPhone,
    /// An OTP was requested; waiting for the user to type it.
    NeedsCode,
    /// Telegram requires the two-step verification password.
    NeedsPassword,
    /// Session is authorized and usable.
    Authorized,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignInOutcome {
    Authorized,
    PasswordRequired,
}

/// Holds the short-lived tokens between login steps.
pub struct LoginFlow {
    api_hash: String,
    login_token: Option<LoginToken>,
    password_token: Option<PasswordToken>,
}

impl LoginFlow {
    pub fn new(api_hash: impl Into<String>) -> Self {
        Self {
            api_hash: api_hash.into(),
            login_token: None,
            password_token: None,
        }
    }

    pub fn set_api_hash(&mut self, api_hash: impl Into<String>) {
        self.api_hash = api_hash.into();
    }

    pub async fn is_authorized(client: &Client) -> Result<bool, String> {
        client
            .is_authorized()
            .await
            .map_err(|e| format!("session check failed: {e:?}"))
    }

    /// Ask Telegram to send a login code to the phone number.
    pub async fn request_code(&mut self, client: &Client, phone: &str) -> Result<(), String> {
        if phone.trim().is_empty() {
            return Err("phone number is required".to_string());
        }
        if self.api_hash.trim().is_empty() {
            return Err("api_hash is required (get it from my.telegram.org)".to_string());
        }

        let token = client
            .request_login_code(phone.trim(), self.api_hash.trim())
            .await
            .map_err(|e| format!("could not request login code: {e:?}"))?;

        self.login_token = Some(token);
        Ok(())
    }

    /// Submit the OTP that Telegram delivered to the account.
    pub async fn submit_code(
        &mut self,
        client: &Client,
        code: &str,
    ) -> Result<SignInOutcome, String> {
        let token = self
            .login_token
            .as_ref()
            .ok_or_else(|| "no login code was requested yet".to_string())?;

        match client.sign_in(token, code.trim()).await {
            Ok(_) => {
                self.login_token = None;
                Ok(SignInOutcome::Authorized)
            }
            Err(SignInError::PasswordRequired(password_token)) => {
                self.password_token = Some(password_token);
                Ok(SignInOutcome::PasswordRequired)
            }
            Err(err) => Err(format!("sign-in failed: {err:?}")),
        }
    }

    /// Submit the two-step verification password (if the account has one).
    pub async fn submit_password(&mut self, client: &Client, password: &str) -> Result<(), String> {
        // `check_password` consumes the token, so take it out of the flow.
        let token = self
            .password_token
            .take()
            .ok_or_else(|| "no password challenge in progress".to_string())?;

        client
            .check_password(token, password.as_bytes())
            .await
            .map_err(|e| format!("password check failed: {e:?}"))?;

        Ok(())
    }

    pub fn reset(&mut self) {
        self.login_token = None;
        self.password_token = None;
    }
}
