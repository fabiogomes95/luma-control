//! O que a interface pode pedir. Gravações passam uma de cada vez.
use super::{
    Error, Result,
    backup::{Change, Entry, History, State, Summary},
    config::{Config, parse_host},
    discovery,
    glasshouse::{self, Glasshouse},
    luma::{self, Frame, LumaClient, Rotation, Snapshot, Version},
    secrets::{Secret, SecretStore},
    ssh::{self, SshState},
};
use serde::Serialize;
use std::{
    net::{Ipv4Addr, SocketAddr},
    path::PathBuf,
    sync::Arc,
};
use tokio::sync::{Mutex, RwLock};

const DEVICE_NAME: &str = "Luma Control";
const HISTORY_SHOWN: usize = 20;

pub struct Ports {
    pub luma: u16,
    pub glasshouse: u16,
}

impl Default for Ports {
    fn default() -> Self {
        Self { luma: luma::PORT, glasshouse: glasshouse::PORT }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Link {
    NotConfigured,
    Offline,
    NotPaired,
    Online,
}

#[derive(Clone, Debug, Serialize)]
pub struct Status {
    pub link: Link,
    pub host: Option<Ipv4Addr>,
    pub version: Option<Version>,
    pub rotation: Option<Rotation>,
    pub glasshouse: Option<Glasshouse>,
}

pub struct Service {
    config_path: PathBuf,
    config: RwLock<Config>,
    history: History,
    secrets: Arc<dyn SecretStore>,
    ports: Ports,
    writing: Mutex<()>,
}

impl Service {
    pub fn new(
        config_dir: PathBuf,
        data_dir: PathBuf,
        secrets: Arc<dyn SecretStore>,
        ports: Ports,
    ) -> Self {
        let config_path = config_dir.join("config.json");
        Self {
            config: RwLock::new(Config::load(&config_path)),
            config_path,
            history: History::new(data_dir.join("history")),
            secrets,
            ports,
            writing: Mutex::new(()),
        }
    }

    pub async fn status(&self) -> Result<Status> {
        let mut status =
            Status { link: Link::NotConfigured, host: None, version: None, rotation: None, glasshouse: None };
        let Ok(host) = self.host().await else { return Ok(status) };
        status.host = Some(host);
        let (device, token) =
            tokio::try_join!(self.secret(Secret::LumaDevice), self.secret(Secret::GlasshouseRead))?;
        let luma = async {
            let client = self.client(host)?;
            match &device {
                Some(device) => client.snapshot(device).await.map(Some),
                None => client.is_luma().await.then_some(None).ok_or(Error::Offline),
            }
        };
        let address = SocketAddr::from((host, self.ports.glasshouse));
        let (luma, glasshouse) = tokio::join!(luma, glasshouse::read(address, token.as_deref()));
        status.link = match luma {
            Ok(Some(snapshot)) => {
                status.rotation = Rotation::of(&snapshot.settings).ok();
                status.version = Some(snapshot.version);
                Link::Online
            }
            Ok(None) | Err(Error::NotPaired) => Link::NotPaired,
            Err(Error::Offline | Error::Timeout) => Link::Offline,
            Err(error) => return Err(error),
        };
        // Com a TV desligada, o Glasshouse parado não é notícia.
        if status.link != Link::Offline {
            status.glasshouse = Some(glasshouse);
        }
        Ok(status)
    }

    pub async fn ssh(&self) -> Result<SshState> {
        Ok(ssh::check(self.host().await?).await)
    }

    pub async fn pair(&self, host: &str, pin: &str) -> Result<()> {
        let host = parse_host(host)?;
        let pin: String = pin.chars().filter(char::is_ascii_digit).collect();
        if pin.is_empty() {
            return Err(Error::Invalid("Digite o PIN mostrado na TV."));
        }
        let _writing = self.writing.lock().await;
        // Antes de gastar o PIN, confirma que a chave vai ter onde ficar.
        self.secret(Secret::LumaDevice).await?;
        let device = self.client(host)?.pair(&pin, DEVICE_NAME).await?;
        self.store(Secret::LumaDevice, device).await?;
        self.set_host(host).await
    }

    /// Mesma TV em outro endereço: a chave continua valendo.
    pub async fn move_to(&self, host: &str) -> Result<()> {
        let host = parse_host(host)?;
        if !self.client(host)?.is_luma().await {
            return Err(Error::Offline);
        }
        self.set_host(host).await
    }

    pub async fn discover(&self) -> Result<Vec<Ipv4Addr>> {
        Ok(discovery::find(self.host().await?, self.ports.luma).await)
    }

    pub async fn set_glasshouse_token(&self, token: &str) -> Result<()> {
        let token = token.trim();
        if token.len() < 16 || !token.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(Error::Invalid("O token de leitura tem pelo menos 16 caracteres, sem espaços."));
        }
        let address = SocketAddr::from((self.host().await?, self.ports.glasshouse));
        match glasshouse::read(address, Some(token)).await {
            Glasshouse::Ready { .. } => self.store(Secret::GlasshouseRead, token.to_owned()).await,
            Glasshouse::TokenRefused => Err(Error::Invalid("O Glasshouse recusou esse token.")),
            _ => Err(Error::Invalid("O Glasshouse não respondeu, então o token não foi salvo.")),
        }
    }

    pub async fn frame(&self, known: Option<&str>) -> Result<Option<Frame>> {
        let (client, device) = self.paired().await?;
        client.frame(&device, known).await
    }

    pub fn history(&self) -> Vec<Summary> {
        self.history.list(HISTORY_SHOWN)
    }

    pub async fn set_rotation(&self, rotation: Rotation, accept_untested: bool) -> Result<()> {
        let after = rotation.validate()?;
        let _writing = self.writing.lock().await;
        let (client, device) = self.paired().await?;
        let snapshot = client.snapshot(&device).await?;
        supported(&snapshot, accept_untested)?;
        let before = Rotation::of(&snapshot.settings)?;
        if before.minutes.is_some() != after.minutes.is_some() {
            return Err(Error::Invalid("Esta versão do Luma não permite escolher o intervalo."));
        }
        if before == after {
            return Ok(());
        }
        let change = Change::Rotation { before, after };
        let mut entry = self.history.record(change, &snapshot.version.number, &snapshot.settings)?;
        match write_rotation(&client, &device, snapshot, after).await {
            Ok(()) => self.finish(&mut entry, State::Applied),
            Err(error) => {
                if matches!(error, Error::Refused(_) | Error::NotPaired) {
                    self.history.discard(entry.id);
                }
                Err(error)
            }
        }
    }

    /// Só volta se a TV ainda está como a mudança deixou, ou com `force`.
    pub async fn undo(&self, id: u64, force: bool, accept_untested: bool) -> Result<()> {
        let _writing = self.writing.lock().await;
        let mut entry = self.history.get(id)?;
        if entry.state == State::Undone {
            return Ok(());
        }
        let (client, device) = self.paired().await?;
        let snapshot = client.snapshot(&device).await?;
        supported(&snapshot, accept_untested)?;
        let Change::Rotation { before, after } = entry.change;
        let current = Rotation::of(&snapshot.settings)?;
        if current != before {
            if current != after && !force {
                return Err(Error::Conflict);
            }
            entry.settings_before_undo = Some(snapshot.settings.clone());
            self.history.save(&entry)?;
            write_rotation(&client, &device, snapshot, before).await?;
        }
        self.finish(&mut entry, State::Undone)
    }

    fn finish(&self, entry: &mut Entry, state: State) -> Result<()> {
        entry.state = state;
        self.history.save(entry)
    }

    async fn host(&self) -> Result<Ipv4Addr> {
        self.config.read().await.host.ok_or(Error::NotConfigured)
    }

    async fn set_host(&self, host: Ipv4Addr) -> Result<()> {
        let mut config = self.config.write().await;
        let next = Config { host: Some(host) };
        next.save(&self.config_path)?;
        *config = next;
        Ok(())
    }

    fn client(&self, host: Ipv4Addr) -> Result<LumaClient> {
        LumaClient::new(SocketAddr::from((host, self.ports.luma)))
    }

    async fn paired(&self) -> Result<(LumaClient, String)> {
        let client = self.client(self.host().await?)?;
        let device = self.secret(Secret::LumaDevice).await?.ok_or(Error::NotPaired)?;
        Ok((client, device))
    }

    async fn secret(&self, secret: Secret) -> Result<Option<String>> {
        let secrets = self.secrets.clone();
        tokio::task::spawn_blocking(move || secrets.get(secret)).await.map_err(|_| Error::Secrets)?
    }

    async fn store(&self, secret: Secret, value: String) -> Result<()> {
        let secrets = self.secrets.clone();
        tokio::task::spawn_blocking(move || secrets.set(secret, &value))
            .await
            .map_err(|_| Error::Secrets)?
    }
}

fn supported(snapshot: &Snapshot, accept_untested: bool) -> Result<()> {
    if snapshot.version.tested || accept_untested {
        Ok(())
    } else {
        Err(Error::Untested(snapshot.version.number.clone()))
    }
}

/// Grava e lê de volta: a resposta da gravação sozinha não prova o resultado.
async fn write_rotation(
    client: &LumaClient,
    device: &str,
    mut snapshot: Snapshot,
    rotation: Rotation,
) -> Result<()> {
    rotation.apply(&mut snapshot.settings);
    client.save_settings(device, "wallpaper_cycle", &snapshot.settings).await?;
    let now = client.snapshot(device).await?;
    if Rotation::of(&now.settings)? == rotation { Ok(()) } else { Err(Error::NotApplied) }
}
