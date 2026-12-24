//! Segredos no chaveiro do sistema. Nunca vão para arquivo.
use super::{Error, Result};
use std::{collections::HashMap, sync::Mutex};

const SERVICE: &str = "luma-control";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Secret {
    LumaDevice,
    GlasshouseRead,
}

impl Secret {
    fn name(self) -> &'static str {
        match self {
            Self::LumaDevice => "luma-device",
            Self::GlasshouseRead => "glasshouse-read-token",
        }
    }
}

/// As chamadas podem bloquear (o chaveiro pode pedir senha): use fora do executor assíncrono.
pub trait SecretStore: Send + Sync {
    fn get(&self, secret: Secret) -> Result<Option<String>>;
    fn set(&self, secret: Secret, value: &str) -> Result<()>;
    fn delete(&self, secret: Secret) -> Result<()>;
}

pub struct SystemKeyring;

impl SystemKeyring {
    fn entry(secret: Secret) -> Result<keyring::Entry> {
        keyring::Entry::new(SERVICE, secret.name()).map_err(|_| Error::Secrets)
    }
}

impl SecretStore for SystemKeyring {
    fn get(&self, secret: Secret) -> Result<Option<String>> {
        match Self::entry(secret)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(Error::Secrets),
        }
    }

    fn set(&self, secret: Secret, value: &str) -> Result<()> {
        Self::entry(secret)?.set_password(value).map_err(|_| Error::Secrets)
    }

    fn delete(&self, secret: Secret) -> Result<()> {
        match Self::entry(secret)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(Error::Secrets),
        }
    }
}

/// Usado nos testes: nada sai da memória.
#[derive(Default)]
pub struct MemoryStore(Mutex<HashMap<Secret, String>>);

impl SecretStore for MemoryStore {
    fn get(&self, secret: Secret) -> Result<Option<String>> {
        Ok(self.0.lock().map_err(|_| Error::Secrets)?.get(&secret).cloned())
    }

    fn set(&self, secret: Secret, value: &str) -> Result<()> {
        self.0.lock().map_err(|_| Error::Secrets)?.insert(secret, value.into());
        Ok(())
    }

    fn delete(&self, secret: Secret) -> Result<()> {
        self.0.lock().map_err(|_| Error::Secrets)?.remove(&secret);
        Ok(())
    }
}
