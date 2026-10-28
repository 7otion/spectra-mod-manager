use super::NexusApiKey;
use crate::error::AppError;

pub struct NexusKeyStore;

#[cfg(windows)]
impl NexusKeyStore {
    const TARGET: &str = "Spectra Mod Manager/Nexus Mods";
    const PERSISTENCE: &str = "Local";

    pub fn save(key: &NexusApiKey) -> Result<(), AppError> {
        Self::entry()?.set_password(&key.text).map_err(Self::error)
    }

    pub fn load() -> Result<Option<NexusApiKey>, AppError> {
        match Self::entry()?.get_password() {
            Ok(text) => NexusApiKey::try_from(text).map(Some),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(error) => Err(Self::error(error)),
        }
    }

    pub fn remove() -> Result<(), AppError> {
        match Self::entry()?.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(error) => Err(Self::error(error)),
        }
    }

    fn entry() -> Result<keyring_core::Entry, AppError> {
        use keyring_core::api::CredentialStoreApi;

        let modifiers = std::collections::HashMap::from([
            ("target", Self::TARGET),
            ("persistence", Self::PERSISTENCE),
        ]);
        windows_native_keyring_store::Store::new()
            .and_then(|store| store.build("", "", Some(&modifiers)))
            .map_err(Self::error)
    }

    fn error(error: keyring_core::Error) -> AppError {
        AppError::Custom(format!("Windows Credential Manager: {error}"))
    }
}

#[cfg(not(windows))]
impl NexusKeyStore {
    pub fn save(_key: &NexusApiKey) -> Result<(), AppError> {
        unimplemented!("keeping the Nexus key on this platform")
    }

    pub fn load() -> Result<Option<NexusApiKey>, AppError> {
        unimplemented!("reading the Nexus key on this platform")
    }

    pub fn remove() -> Result<(), AppError> {
        unimplemented!("removing the Nexus key on this platform")
    }
}
