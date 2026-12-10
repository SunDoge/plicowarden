use super::*;
use bitwarden_api_api::models::{
    AuthRequestCreateRequestModel, AuthRequestType, PrivateKeysResponseModel,
    TwoFactorEmailLoginRequestModel,
};
use bitwarden_core::{
    client::{
        login_method::UserLoginMethod,
        persisted_state::{AUTHENTICATION_TOKENS, AuthenticationTokens, USER_LOGIN_METHOD},
    },
    key_management::{
        account_cryptographic_state::WrappedAccountCryptographicState,
        crypto::{AuthRequestMethod, InitUserCryptoMethod, InitUserCryptoRequest},
    },
};
use bitwarden_encoding::B64Url;

const DEVICE_CLIENT_ID: &str = "desktop";
const APPROVAL_TIMEOUT: Duration = Duration::from_secs(120);
const POLL_INTERVAL: Duration = Duration::from_secs(3);

pub(super) struct ApprovedDeviceLogin {
    client: PasswordManagerClient,
    tokens: bitwarden_state::persisted_value::PersistedValue<AUTHENTICATION_TOKENS>,
    login_method: bitwarden_state::persisted_value::PersistedValue<USER_LOGIN_METHOD>,
    email: String,
    icon_base_url: String,
    id: uuid::Uuid,
    code: Zeroizing<String>,
    private_key: Zeroizing<Vec<u8>>,
    protected_key: String,
    wraps_master_key: bool,
    pub(super) expires: Instant,
}

#[derive(Deserialize)]
pub(super) struct IdentityToken {
    access_token: Zeroizing<String>,
    refresh_token: Option<Zeroizing<String>>,
    expires_in: u64,
    #[serde(rename = "privateKey", alias = "PrivateKey")]
    private_key: Option<String>,
    #[serde(rename = "accountKeys")]
    account_keys: Option<PrivateKeysResponseModel>,
    #[serde(rename = "AccountKeys")]
    legacy_account_keys: Option<PrivateKeysResponseModel>,
    #[serde(alias = "Key")]
    pub(super) key: Option<String>,
    #[serde(rename = "userDecryptionOptions", alias = "UserDecryptionOptions")]
    decryption: Option<PasswordDecryption>,
}

#[derive(Deserialize)]
struct PasswordDecryption {
    #[serde(rename = "masterPasswordUnlock", alias = "MasterPasswordUnlock")]
    unlock: Option<bitwarden_api_api::models::MasterPasswordUnlockResponseModel>,
}

impl IdentityToken {
    pub(super) fn user_id(&self) -> Result<bitwarden_core::UserId, &'static str> {
        token_user_id(&self.access_token)
    }

    pub(super) fn account_crypto(&self) -> Result<WrappedAccountCryptographicState, String> {
        if let Some(keys) = self
            .account_keys
            .as_ref()
            .or(self.legacy_account_keys.as_ref())
        {
            return WrappedAccountCryptographicState::try_from(keys)
                .map_err(|_| "Invalid encrypted account keys.".into());
        }
        Ok(WrappedAccountCryptographicState::V1 {
            private_key: self
                .private_key
                .as_deref()
                .ok_or("The identity server did not return encrypted account keys.")?
                .parse()
                .map_err(|_| "Invalid encrypted account private key.")?,
        })
    }

    pub(super) fn password_unlock(
        &self,
        email: &str,
        kdf: bitwarden_crypto::Kdf,
    ) -> Result<MasterPasswordUnlockData, String> {
        if let Some(unlock) = self
            .decryption
            .as_ref()
            .and_then(|data| data.unlock.as_ref())
        {
            return MasterPasswordUnlockData::try_from(unlock)
                .map_err(|_| "The server returned invalid master password unlock data.".into());
        }
        Ok(MasterPasswordUnlockData {
            kdf,
            salt: email.to_owned(),
            master_key_wrapped_user_key: self
                .key
                .as_deref()
                .ok_or("The identity server did not return a protected user key.")?
                .parse()
                .map_err(|_| "Invalid protected user key.")?,
            contained_key_id: None,
        })
    }

    pub(super) fn into_authentication_tokens(self) -> Result<AuthenticationTokens, String> {
        Ok(AuthenticationTokens {
            access_token: self.access_token.to_string(),
            refresh_token: self.refresh_token.map(|value| value.to_string()),
            expires_on: Utc::now().timestamp().saturating_add(
                i64::try_from(self.expires_in).map_err(|_| "Invalid session lifetime.")?,
            ),
        })
    }
}

fn token_user_id(token: &str) -> Result<bitwarden_core::UserId, &'static str> {
    #[derive(Deserialize)]
    struct Claims {
        sub: Option<String>,
    }

    // Read the account ID from the token returned by the identity server.
    // The server validates the bearer token on the subsequent vault sync.
    // Some compatible servers omit the SDK's required scope claim.
    const INVALID: &str = "The identity server returned an invalid access token.";
    let mut parts = token.split('.');
    let (Some(header), Some(payload), Some(signature), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(INVALID);
    };
    if header.is_empty() || signature.is_empty() {
        return Err(INVALID);
    }
    let payload = B64Url::try_from(payload).map_err(|_| INVALID)?;
    let claims: Claims = serde_json::from_slice(payload.as_bytes()).map_err(|_| INVALID)?;
    claims
        .sub
        .as_deref()
        .and_then(|sub| uuid::Uuid::parse_str(sub).ok())
        .map(bitwarden_core::UserId::new)
        .ok_or("The access token did not identify the signed-in user.")
}

#[derive(Deserialize)]
pub(super) struct IdentityVerification {
    #[serde(rename = "twoFactorProviders2", alias = "TwoFactorProviders2")]
    providers: HashMap<String, serde_json::Value>,
}

impl IdentityVerification {
    pub(super) fn options(&self) -> Vec<TwoFactorOption> {
        use TwoFactorProviderId::*;
        [
            (&["0"][..], Authenticator, "Authenticator app", true),
            (&["1"][..], Email, "Email", true),
            (&["3"][..], Yubikey, "YubiKey OTP", true),
            (&["2", "6"][..], Duo, "Duo", false),
            (&["7"][..], Webauthn, "WebAuthn", false),
        ]
        .into_iter()
        .filter_map(|(codes, id, label, supported)| {
            let data = codes.iter().find_map(|code| self.providers.get(*code))?;
            let hint = matches!(id, Email)
                .then(|| {
                    data.get("Email")
                        .or_else(|| data.get("email"))
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_owned)
                })
                .flatten();
            Some(TwoFactorOption {
                id,
                label,
                hint,
                supported,
            })
        })
        .collect()
    }
}

impl VaultService {
    // The pinned SDK's completion consumes the request even before approval
    // and drops identity 2FA challenges. Keep the request in this worker and
    // use the SDK for key generation, decryption and vault synchronization.
    pub(crate) async fn login_with_device(
        &mut self,
        mut config: LoginRequest,
        fingerprint: impl FnOnce(String) + Send,
        progress: impl Fn(LoginStage) + Send + Sync,
    ) -> Result<LoginOutcome, String> {
        self.lock();
        config.email = config.email.trim().to_lowercase();
        if config.email.is_empty() {
            return Err("Enter your email address.".into());
        }
        let (settings, icon_base_url) = login_configuration(&config)?;
        let registry = bitwarden_state::registry::StateRegistry::new_with_memory_db();
        let state = Arc::new(crate::cache::State::new(&registry));
        let tokens = registry.value::<AUTHENTICATION_TOKENS>();
        let login_method = registry.value::<USER_LOGIN_METHOD>();
        let client = diagnostics::client_with_state(settings, registry);
        client
            .0
            .flags()
            .load(HashMap::from([("strict-cipher-decryption".into(), true)]))
            .await;
        let auth = client
            .0
            .auth()
            .new_auth_request(&config.email)
            .map_err(|_| "Could not create the device sign-in keys.")?;
        let code = Zeroizing::new(auth.access_code);
        let private_key = Zeroizing::new(Vec::from(auth.private_key));
        let api = client.0.internal.get_api_configurations();
        let requests = api.api_client.auth_requests_api();
        let expires = Instant::now() + APPROVAL_TIMEOUT;
        let device_identifier = self.device_id()?.to_string();
        let request = requests.post(Some(AuthRequestCreateRequestModel {
            email: config.email.clone(),
            public_key: auth.public_key.to_string(),
            device_identifier,
            access_code: code.to_string(),
            r#type: AuthRequestType::AuthenticateAndUnlock,
        })).await.map_err(|_| "Could not send the device request. Check the server or sign in with your master password.")?;
        let id = request
            .id
            .ok_or("The server did not return a device request ID.")?;
        fingerprint(auth.fingerprint);
        let approval = tokio::time::timeout_at(tokio::time::Instant::from_std(expires), async {
            loop {
                tokio::time::sleep(POLL_INTERVAL).await;
                let response = requests
                    .get_response(id, Some(&code))
                    .await
                    .map_err(|_| "Could not check the device request. Start a new sign-in.")?;
                if response.id != Some(id) {
                    return Err("The server returned a different device request.");
                }
                if response.request_approved == Some(true) {
                    return Ok(response);
                }
                if response.response_date.is_some() {
                    return Err("The other device declined the sign-in request.");
                }
            }
        })
        .await
        .map_err(|_| "The device sign-in request expired. Try again.")??;
        let pending = ApprovedDeviceLogin {
            client,
            tokens,
            login_method,
            email: config.email.clone(),
            icon_base_url,
            id,
            code,
            private_key,
            protected_key: approval
                .key
                .ok_or("The approval did not contain a vault key.")?,
            wraps_master_key: approval.master_password_hash.is_some(),
            expires,
        };
        self.cache_state = Some(state);
        self.cache_config = Some(config);
        self.finish_device_login(pending, None, &progress).await
    }

    pub(super) async fn submit_device_verification(
        &mut self,
        request: TwoFactorSubmitRequest,
        progress: &(dyn Fn(LoginStage) + Sync),
    ) -> Result<LoginOutcome, String> {
        let provider = parse_two_factor_provider(&request.provider)?;
        if request.token.trim().is_empty() {
            return Err("Enter the verification code.".into());
        }
        let pending = self
            .pending_device_login
            .take()
            .ok_or("Start a new device sign-in.")?;
        self.finish_device_login(pending, Some((provider, request.token.trim())), progress)
            .await
    }

    pub(super) async fn send_device_verification_email(
        &self,
        pending: &ApprovedDeviceLogin,
    ) -> Result<(), String> {
        pending
            .client
            .0
            .internal
            .get_api_configurations()
            .api_client
            .two_factor_api()
            .send_email_login(Some(TwoFactorEmailLoginRequestModel {
                master_password_hash: None,
                otp: None,
                auth_request_access_code: Some(pending.code.to_string()),
                secret: None,
                email: pending.email.clone(),
                auth_request_id: Some(pending.id.to_string()),
                sso_email2_fa_session_token: None,
                device_identifier: Some(self.device_id()?.to_string()),
            }))
            .await
            .map_err(|_| "Could not send the email verification code.".into())
    }

    async fn finish_device_login(
        &mut self,
        pending: ApprovedDeviceLogin,
        verification: Option<(TwoFactorProvider, &str)>,
        progress: &(dyn Fn(LoginStage) + Sync),
    ) -> Result<LoginOutcome, String> {
        if pending.expires <= Instant::now() {
            return Err("The device sign-in request expired. Start a new sign-in.".into());
        }
        progress(LoginStage::Authenticating);
        let api = pending.client.0.internal.get_api_configurations();
        let device_identifier = self.device_id()?.to_string();
        let body = {
            let mut form = url::form_urlencoded::Serializer::new(String::new());
            form.extend_pairs([
                ("grant_type", "password"),
                ("scope", "api offline_access"),
                ("username", &pending.email),
                ("password", &pending.code),
                ("authRequest", &pending.id.to_string()),
                ("client_id", DEVICE_CLIENT_ID),
                ("deviceIdentifier", &device_identifier),
                ("deviceName", "Plicowarden"),
                ("deviceType", &(api.device_type as u8).to_string()),
            ]);
            if let Some((provider, token)) = &verification {
                form.append_pair("twoFactorProvider", &(provider.clone() as u8).to_string());
                form.append_pair("twoFactorToken", token);
            }
            form.finish()
        };
        let response = api
            .identity_config
            .client
            .post(format!("{}/connect/token", api.identity_config.base_path))
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(body)
            .send()
            .await
            .map_err(|_| "Could not contact the identity server.")?;
        let status = response.status();
        let payload = Zeroizing::new(
            response
                .bytes()
                .await
                .map_err(|_| "Could not read the device sign-in response.")?
                .to_vec(),
        );
        if !status.is_success() {
            if let Ok(challenge) = serde_json::from_slice::<IdentityVerification>(&payload) {
                let providers = challenge.options();
                if !providers.is_empty() {
                    self.pending_device_login = Some(pending);
                    return if verification.is_some() {
                        Err("Verification failed. Check the code and try again.".into())
                    } else {
                        Ok(LoginOutcome::TwoFactorRequired { providers })
                    };
                }
            }
            if verification.is_some() && status == http::StatusCode::BAD_REQUEST {
                self.pending_device_login = Some(pending);
                return Err("Verification failed. Check the code and try again.".into());
            }
            return Err("The server rejected device sign-in. Start a new request or use your master password.".into());
        }
        let token: IdentityToken = serde_json::from_slice(&payload)
            .map_err(|_| "The server returned an invalid device sign-in response.")?;
        let user_id = token.user_id()?;
        let method = if pending.wraps_master_key {
            AuthRequestMethod::MasterKey {
                protected_master_key: pending
                    .protected_key
                    .parse()
                    .map_err(|_| "Invalid protected master key.")?,
                auth_request_key: token
                    .key
                    .as_deref()
                    .ok_or("The identity server did not return a protected user key.")?
                    .parse()
                    .map_err(|_| "Invalid protected user key.")?,
            }
        } else {
            AuthRequestMethod::UserKey {
                protected_user_key: pending
                    .protected_key
                    .parse()
                    .map_err(|_| "Invalid approved vault key.")?,
            }
        };
        let kdf = pending
            .client
            .0
            .auth()
            .prelogin(pending.email.clone())
            .await
            .map_err(|_| "Could not read the account key settings. Start a new sign-in.")?;
        let account_cryptographic_state = token.account_crypto()?;
        pending
            .client
            .0
            .crypto()
            .initialize_user_crypto(InitUserCryptoRequest {
                user_id: Some(user_id),
                kdf_params: kdf.clone(),
                email: pending.email.clone(),
                account_cryptographic_state,
                method: InitUserCryptoMethod::AuthRequest {
                    request_private_key: B64::from(pending.private_key.as_slice()),
                    method,
                },
                upgrade_token: None,
            })
            .await
            .map_err(|_| "Could not decrypt the vault key from the approved request.")?;
        pending
            .login_method
            .set(UserLoginMethod::Username {
                client_id: DEVICE_CLIENT_ID.into(),
                email: pending.email.clone(),
                kdf,
            })
            .await
            .map_err(|_| "Could not save the device login method.")?;
        pending
            .tokens
            .set(token.into_authentication_tokens()?)
            .await
            .map_err(|_| "Could not store the device sign-in session.")?;
        let snapshot = self
            .establish_session(
                pending.email,
                pending.client,
                pending.icon_base_url,
                progress,
            )
            .await?;
        Ok(LoginOutcome::Authenticated { snapshot })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_login_reads_the_user_id_with_or_without_scope_claims() {
        use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

        let id = uuid::Uuid::from_u128(1);
        for extra_claims in ["", r#","scope":"api""#, r#","scope":["api"]"#] {
            let claims = format!(r#"{{"sub":"{id}","exp":2147483647{extra_claims}}}"#);
            let token = format!("e30.{}.signature", URL_SAFE_NO_PAD.encode(claims));
            assert_eq!(token_user_id(&token), Ok(bitwarden_core::UserId::new(id)));
        }
        for claims in [r#"{}"#, r#"{"sub":"not-a-user-id"}"#] {
            let token = format!("e30.{}.signature", URL_SAFE_NO_PAD.encode(claims));
            assert_eq!(
                token_user_id(&token),
                Err("The access token did not identify the signed-in user.")
            );
        }
        assert!(token_user_id("not-a-jwt").is_err());
    }

    #[test]
    fn device_login_challenge_recognizes_authenticator_without_metadata() {
        let challenge: IdentityVerification =
            serde_json::from_str(r#"{"error":"invalid_grant","TwoFactorProviders2":{"0":null}}"#)
                .unwrap();
        assert!(matches!(
            challenge.options().as_slice(),
            [TwoFactorOption {
                id: TwoFactorProviderId::Authenticator,
                supported: true,
                ..
            }]
        ));
    }
}
