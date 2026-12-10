use super::{
    device_login::{IdentityToken, IdentityVerification},
    *,
};
use bitwarden_api_api::models::TwoFactorEmailLoginRequestModel;
use bitwarden_core::{
    client::login_method::UserLoginMethod,
    key_management::{
        MasterPasswordAuthenticationData,
        crypto::{InitUserCryptoMethod, InitUserCryptoRequest},
    },
};
use futures_util::FutureExt;
use std::panic::AssertUnwindSafe;

const CLIENT_ID: &str = "web";

async fn password_authentication(
    client: &PasswordManagerClient,
    email: &str,
    password: &str,
) -> Result<MasterPasswordAuthenticationData, String> {
    let kdf = client
        .0
        .auth()
        .prelogin(email.to_owned())
        .await
        .map_err(|error| {
            format!(
                "Could not read account key settings.{}",
                diagnostics::error_detail(&error)
            )
        })?;
    MasterPasswordAuthenticationData::derive(password, &kdf, email)
        .map_err(|_| "Could not derive the master password authentication hash.".into())
}

impl VaultService {
    // The pinned SDK's legacy password grant hardcodes a shared device ID.
    // Send that grant explicitly and use the SDK for prelogin and key handling.
    pub(super) async fn password_grant(
        &self,
        client: &PasswordManagerClient,
        email: &str,
        password: &str,
        verification: Option<(TwoFactorProvider, &str)>,
    ) -> Result<Option<Vec<TwoFactorOption>>, String> {
        AssertUnwindSafe(self.send_password_grant(client, email, password, verification))
            .catch_unwind()
            .await
            .map_err(|_| "The Bitwarden SDK could not process the sign-in response.")?
    }

    async fn send_password_grant(
        &self,
        client: &PasswordManagerClient,
        email: &str,
        password: &str,
        verification: Option<(TwoFactorProvider, &str)>,
    ) -> Result<Option<Vec<TwoFactorOption>>, String> {
        let _timing = diagnostics::Timing::new("password_login");
        let auth = password_authentication(client, email, password).await?;
        let config = client.0.internal.get_api_configurations();
        let device = self.device_id()?;
        let body = {
            let hash = Zeroizing::new(auth.master_password_authentication_hash.to_string());
            let mut form = url::form_urlencoded::Serializer::new(String::new());
            form.extend_pairs([
                ("grant_type", "password"),
                ("scope", "api offline_access"),
                ("username", email),
                ("password", &hash),
                ("client_id", CLIENT_ID),
                ("deviceType", &(config.device_type as u8).to_string()),
                ("deviceIdentifier", &device.to_string()),
                ("deviceName", "Plicowarden"),
            ]);
            if let Some((provider, token)) = verification {
                form.append_pair("twoFactorProvider", &(provider as u8).to_string());
                form.append_pair("twoFactorToken", token);
                form.append_pair("twoFactorRemember", "false");
            }
            form.finish()
        };
        let identity = &config.identity_config;
        let response = identity
            .client
            .post(format!("{}/connect/token", identity.base_path))
            .header(
                http::header::CONTENT_TYPE,
                "application/x-www-form-urlencoded",
            )
            .header(http::header::ACCEPT, "application/json")
            .timeout(Duration::from_secs(30))
            .body(body)
            .send()
            .await
            .map_err(|_| "Could not contact the identity server.")?;
        let status = response.status();
        let payload = Zeroizing::new(
            response
                .bytes()
                .await
                .map_err(|_| "Could not read the sign-in response.")?
                .to_vec(),
        );
        if !status.is_success() {
            if let Ok(challenge) = serde_json::from_slice::<IdentityVerification>(&payload) {
                let providers = challenge.options();
                if !providers.is_empty() {
                    return Ok(Some(providers));
                }
            }
            return Err(format!(
                "The identity server rejected sign-in (HTTP {}).",
                status.as_u16()
            ));
        }

        let token: IdentityToken = serde_json::from_slice(&payload)
            .map_err(|_| "The identity server returned an invalid sign-in response.")?;
        let unlock = token.password_unlock(email, auth.kdf)?;
        let method = UserLoginMethod::Username {
            client_id: CLIENT_ID.into(),
            email: unlock.salt.clone(),
            kdf: unlock.kdf.clone(),
        };
        client
            .0
            .crypto()
            .initialize_user_crypto(InitUserCryptoRequest {
                user_id: Some(token.user_id()?),
                kdf_params: unlock.kdf.clone(),
                email: email.to_owned(),
                account_cryptographic_state: token.account_crypto()?,
                method: InitUserCryptoMethod::MasterPasswordUnlock {
                    password: password.to_owned(),
                    master_password_unlock: unlock,
                },
                upgrade_token: None,
            })
            .await
            .map_err(|_| "Could not decrypt account keys with the master password.")?;
        self.cache_state
            .as_ref()
            .ok_or("Vault session state is unavailable.")?
            .install_session(token.into_authentication_tokens()?, method)
            .await?;
        Ok(None)
    }

    pub(super) async fn send_password_verification_email(
        &self,
        pending: &PendingLogin,
    ) -> Result<(), String> {
        let auth =
            password_authentication(&pending.client, &pending.email, &pending.password).await?;
        pending
            .client
            .0
            .internal
            .get_api_configurations()
            .api_client
            .two_factor_api()
            .send_email_login(Some(TwoFactorEmailLoginRequestModel {
                master_password_hash: Some(auth.master_password_authentication_hash.to_string()),
                otp: None,
                auth_request_access_code: None,
                secret: None,
                email: pending.email.clone(),
                auth_request_id: None,
                sso_email2_fa_session_token: None,
                device_identifier: Some(self.device_id()?.to_string()),
            }))
            .await
            .map_err(|_| "Could not send the email verification code.".into())
    }
}
