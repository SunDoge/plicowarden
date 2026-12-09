use async_trait::async_trait;
use bitwarden_core::key_management::{
    MasterPasswordUnlockData, V2EncryptedMigrationsGracePeriodStart, V2UpgradeToken,
    WebAuthnPrfUnlockData, account_cryptographic_state::WrappedAccountCryptographicState,
    state_bridge::StateBridgeImpl,
};
use bitwarden_crypto::{
    EncString, Kdf, KeyId, SymmetricCryptoKey, safe::PasswordProtectedKeyEnvelope,
};
use std::sync::Mutex;

macro_rules! key_state {
    ($($field:ident: $ty:ty, $set:ident, $get:ident, $clear:ident;)*) => {
        // The SDK needs a state bridge during sync. Each client owns its own
        // bridge. This state stays in memory and follows the client lifetime.
        #[derive(Default)]
        pub(super) struct KeyState {
            $($field: Mutex<Option<$ty>>,)*
        }

        #[async_trait]
        impl StateBridgeImpl for KeyState {
            $(
                async fn $set(&self, value: $ty) {
                    *self.$field.lock().unwrap() = Some(value);
                }

                async fn $get(&self) -> Option<$ty> {
                    self.$field.lock().unwrap().clone()
                }

                async fn $clear(&self) {
                    *self.$field.lock().unwrap() = None;
                }
            )*
        }
    };
}

key_state! {
    user_key: SymmetricCryptoKey, set_user_key, get_user_key, clear_user_key;
    user_key_id: KeyId, set_user_key_id, get_user_key_id, clear_user_key_id;
    persistent_pin_envelope: PasswordProtectedKeyEnvelope,
        set_persistent_pin_envelope, get_persistent_pin_envelope, clear_persistent_pin_envelope;
    ephemeral_pin_envelope: PasswordProtectedKeyEnvelope,
        set_ephemeral_pin_envelope, get_ephemeral_pin_envelope, clear_ephemeral_pin_envelope;
    encrypted_pin: EncString, set_encrypted_pin, get_encrypted_pin, clear_encrypted_pin;
    pin_length: u32, set_pin_length, get_pin_length, clear_pin_length;
    v2_upgrade_token: V2UpgradeToken, set_v2_upgrade_token, get_v2_upgrade_token, clear_v2_upgrade_token;
    account_cryptographic_state: WrappedAccountCryptographicState,
        set_account_cryptographic_state, get_account_cryptographic_state, clear_account_cryptographic_state;
    masterpassword_unlock_data: MasterPasswordUnlockData,
        set_masterpassword_unlock_data, get_masterpassword_unlock_data, clear_masterpassword_unlock_data;
    webauthn_prf_unlock_data: WebAuthnPrfUnlockData,
        set_webauthn_prf_unlock_data, get_webauthn_prf_unlock_data, clear_webauthn_prf_unlock_data;
    kdf_config: Kdf, set_kdf_config, get_kdf_config, clear_kdf_config;
    v2_encrypted_migrations_grace_period_start: V2EncryptedMigrationsGracePeriodStart,
        set_v2_encrypted_migrations_grace_period_start,
        get_v2_encrypted_migrations_grace_period_start,
        clear_v2_encrypted_migrations_grace_period_start;
}
