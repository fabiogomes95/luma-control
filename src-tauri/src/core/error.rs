//! Os erros do app, com a mensagem que aparece para quem usa.
use serde::{Serialize, Serializer, ser::SerializeStruct};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Informe o endereço da TV.")]
    NotConfigured,
    #[error("A TV não respondeu.")]
    Offline,
    #[error("A TV demorou demais para responder.")]
    Timeout,
    #[error("Este computador ainda não está pareado com o Luma.")]
    NotPaired,
    /// Recusa com motivo dado pela própria TV, já no idioma dela.
    #[error("{0}")]
    Refused(String),
    #[error("A TV respondeu num formato que o app não conhece.")]
    Format,
    #[error("O Luma {0} ainda não foi testado com este app.")]
    Untested(String),
    #[error("Este ajuste mudou na TV depois da alteração.")]
    Conflict,
    #[error("A TV não confirmou a mudança.")]
    NotApplied,
    #[error("O TVmaze não respondeu. Confira a internet e tente de novo.")]
    Search,
    #[error("O SSH da TV não respondeu.")]
    Ssh,
    #[error("O chaveiro do sistema não está disponível.")]
    Secrets,
    #[error("Não foi possível guardar a cópia de segurança. Nada foi alterado.")]
    Backup,
    #[error("Não foi possível salvar as configurações do app.")]
    Storage,
    #[error("{0}")]
    Invalid(&'static str),
}

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotConfigured => "not_configured",
            Self::Offline => "offline",
            Self::Timeout => "timeout",
            Self::NotPaired => "not_paired",
            Self::Refused(_) => "refused",
            Self::Format => "format",
            Self::Untested(_) => "untested",
            Self::Conflict => "conflict",
            Self::NotApplied => "not_applied",
            Self::Search => "search",
            Self::Ssh => "ssh",
            Self::Secrets => "secrets",
            Self::Backup => "backup",
            Self::Storage => "storage",
            Self::Invalid(_) => "invalid",
        }
    }
}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        if error.is_timeout() {
            Self::Timeout
        } else if error.is_decode() || error.is_body() {
            Self::Format
        } else {
            Self::Offline
        }
    }
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let mut out = serializer.serialize_struct("Error", 2)?;
        out.serialize_field("code", self.code())?;
        out.serialize_field("message", &self.to_string())?;
        out.end()
    }
}
