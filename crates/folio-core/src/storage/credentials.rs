use super::error::StorageError;

#[cfg(feature = "keyring-store")]
const KEYRING_SERVICE: &str = "markdown-notepad";
#[cfg(feature = "keyring-store")]
const KEYRING_USER: &str = "github-sync-token";

/// Boundary trait for storing and clearing the GitHub access token.
pub trait TokenStore: Send + Sync {
    fn get_token(&self) -> Result<Option<String>, StorageError>;
    fn set_token(&self, token: &str) -> Result<(), StorageError>;
    fn delete_token(&self) -> Result<(), StorageError>;
}

/// OS credential manager implementation via `keyring`.
#[cfg(feature = "keyring-store")]
#[derive(Clone, Debug, Default)]
pub struct KeyringTokenStore;

#[cfg(feature = "keyring-store")]
impl KeyringTokenStore {
    fn entry(&self) -> Result<keyring::Entry, StorageError> {
        keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER)
            .map_err(|err| StorageError::Sync(format!("keyring init failed: {err}")))
    }
}

#[cfg(feature = "keyring-store")]
impl TokenStore for KeyringTokenStore {
    fn get_token(&self) -> Result<Option<String>, StorageError> {
        let entry = self.entry()?;
        match entry.get_password() {
            Ok(token) => Ok(Some(token)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(StorageError::Sync(format!("keyring read failed: {err}"))),
        }
    }

    fn set_token(&self, token: &str) -> Result<(), StorageError> {
        let entry = self.entry()?;
        entry
            .set_password(token)
            .map_err(|err| StorageError::Sync(format!("keyring write failed: {err}")))
    }

    fn delete_token(&self) -> Result<(), StorageError> {
        let entry = self.entry()?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(StorageError::Sync(format!("keyring delete failed: {err}"))),
        }
    }
}
