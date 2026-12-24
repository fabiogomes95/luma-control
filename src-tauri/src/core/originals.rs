//! Cópias locais dos fundos. A API do Luma não devolve a foto, então remover exige ter a cópia.
use super::{Error, Result, config::write_private, luma, ssh};
use std::{fs, net::Ipv4Addr, path::PathBuf};

const FOLDER: &str = "/media/developer/temp/com.ecklf.luma/wallpapers";
const MAX: usize = 12 * 1024 * 1024;

pub struct Originals {
    directory: PathBuf,
}

impl Originals {
    pub fn new(directory: PathBuf) -> Self {
        Self { directory }
    }

    pub fn get(&self, id: &str) -> Option<Vec<u8>> {
        fs::read(self.path(id)?).ok().filter(|bytes| is_jpeg(bytes))
    }

    pub fn has(&self, id: &str) -> bool {
        self.path(id).is_some_and(|path| path.is_file())
    }

    pub fn put(&self, id: &str, bytes: &[u8]) -> Result<()> {
        let path = self.path(id).ok_or(Error::Backup)?;
        write_private(&path, bytes).map_err(|_| Error::Backup)?;
        if self.get(id).as_deref() == Some(bytes) { Ok(()) } else { Err(Error::Backup) }
    }

    /// Exceção aprovada ao uso de SSH: só lê o arquivo.
    pub async fn fetch(&self, host: Ipv4Addr, id: &str) -> Result<()> {
        // Ler de verdade: um arquivo estragado não serve para desfazer uma remoção.
        if self.get(id).is_some() {
            return Ok(());
        }
        if !luma::is_photo(id) {
            return Err(Error::Backup);
        }
        let bytes = ssh::read(host, &format!("{FOLDER}/{id}/original.jpg"), MAX).await;
        let bytes = bytes.filter(|bytes| is_jpeg(bytes)).ok_or(Error::Backup)?;
        self.put(id, &bytes)
    }

    fn path(&self, id: &str) -> Option<PathBuf> {
        luma::is_photo(id).then(|| self.directory.join(format!("{id}.jpg")))
    }
}

/// Início e fim: um arquivo cortado no meio não conta como cópia.
fn is_jpeg(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xff, 0xd8]) && bytes.ends_with(&[0xff, 0xd9])
}
