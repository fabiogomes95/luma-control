//! Preferências locais do app e gravação de arquivos privados.
use super::{Error, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    net::Ipv4Addr,
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

/// Preferências locais sem segredo.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub host: Option<Ipv4Addr>,
}

impl Config {
    pub fn load(path: &Path) -> Self {
        fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|_| Error::Storage)?;
        write_private(path, &bytes).map_err(|_| Error::Storage)
    }
}

/// O Luma só atende na rede local, então só esses endereços fazem sentido.
pub fn parse_host(text: &str) -> Result<Ipv4Addr> {
    const HINT: Error = Error::Invalid("Digite o IP da TV na rede local, como 192.0.2.10.");
    let host: Ipv4Addr = text.trim().parse().map_err(|_| HINT)?;
    if host.is_private() || host.is_loopback() { Ok(host) } else { Err(HINT) }
}

/// Grava inteiro ou não grava, legível só pelo dono.
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let staged = path.with_extension("tmp");
    let mut file =
        fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&staged)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&staged, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aceita_so_enderecos_locais() {
        assert!(parse_host(" 10.0.0.5 ").is_ok());
        for bad in ["", "tv", "8.8.8.8", "10.0.0.5:8787", "http://10.0.0.5"] {
            assert!(parse_host(bad).is_err(), "{bad}");
        }
    }
}
