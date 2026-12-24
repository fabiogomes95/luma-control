//! O que a interface pode pedir. Gravações passam uma de cada vez.
mod widgets;

pub use widgets::{Content, Target};
use super::{
    Error, Result,
    apps::{self, Closable, Freed},
    backup::{Change, Entry, History, State, Summary},
    config::{Config, parse_host},
    discovery,
    glasshouse::{self, Glasshouse},
    images::{self, Crop, Measured, Opened},
    luma::{self, Frame, LumaClient, Rotation, Snapshot, Version},
    originals::Originals,
    secrets::{Secret, SecretStore},
    ssh::{self, SshState},
    tvmaze,
};
use serde::Serialize;
use widgets::Undo;
use image::RgbImage;
use std::{
    collections::HashMap,
    net::{Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};
use tokio::sync::{Mutex, RwLock};

const DEVICE_NAME: &str = "Luma Control";
const HISTORY_SHOWN: usize = 20;
/// Limite do próprio Luma para fotos do usuário.
const MAX_PHOTOS: usize = 30;
const GREETING: usize = 24;

pub struct Ports {
    pub luma: u16,
    pub glasshouse: u16,
    /// Endereço do catálogo de séries.
    pub tvmaze: String,
}

impl Default for Ports {
    fn default() -> Self {
        Self { luma: luma::PORT, glasshouse: glasshouse::PORT, tvmaze: tvmaze::API.into() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Link {
    NotConfigured,
    Offline,
    /// A TV responde, mas o Luma não: em espera ou com ele fechado.
    LumaClosed,
    NotPaired,
    Online,
}

#[derive(Clone, Debug, Serialize)]
pub struct Status {
    pub link: Link,
    pub host: Option<Ipv4Addr>,
    pub version: Option<Version>,
    pub rotation: Option<Rotation>,
    pub greeting: Option<String>,
    pub glasshouse: Option<Glasshouse>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Wallpaper {
    pub id: String,
    /// Vazio nas fotos do usuário.
    pub name: String,
    pub current: bool,
    /// Os que vêm com o Luma só saem pelo controle, na TV.
    pub removable: bool,
    /// `None` enquanto não há cópia local para medir.
    pub black: Option<u8>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Gallery {
    pub items: Vec<Wallpaper>,
    pub photos: usize,
    pub limit: usize,
    /// Fotos sem cópia local: não dá para remover com direito a desfazer.
    pub missing_copies: usize,
}

/// Caminho, data do arquivo e a imagem já decodificada.
type OpenedImage = (PathBuf, Option<SystemTime>, Arc<RgbImage>);

pub struct Service {
    config_path: PathBuf,
    config: RwLock<Config>,
    history: History,
    originals: Originals,
    /// Preto já medido, por id. Uma foto nunca muda com o mesmo id.
    measured: Mutex<HashMap<String, u8>>,
    /// A última imagem aberta para recorte, para não decodificar a cada ajuste.
    opened: Mutex<Option<OpenedImage>>,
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
            originals: Originals::new(data_dir.join("originals")),
            measured: Mutex::default(),
            opened: Mutex::default(),
            secrets,
            ports,
            writing: Mutex::new(()),
        }
    }

    pub async fn status(&self) -> Result<Status> {
        let mut status =
            Status { link: Link::NotConfigured, host: None, version: None, rotation: None, greeting: None, glasshouse: None };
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
                status.greeting = snapshot.greeting().ok().map(str::to_owned);
                status.version = Some(snapshot.version);
                Link::Online
            }
            Ok(None) | Err(Error::NotPaired) => Link::NotPaired,
            Err(Error::Offline | Error::Timeout) => match glasshouse {
                Glasshouse::Ready { .. } | Glasshouse::TokenRefused => Link::LumaClosed,
                Glasshouse::NoToken | Glasshouse::Stopped => Link::Offline,
            },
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

    pub async fn closable_apps(&self) -> Result<Closable> {
        apps::closable(self.host().await?).await
    }

    pub async fn close_apps(&self, ids: &[String]) -> Result<Freed> {
        let _writing = self.writing.lock().await;
        apps::close(self.host().await?, ids).await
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

    pub async fn gallery(&self) -> Result<Gallery> {
        let (client, device) = self.paired().await?;
        let snapshot = client.snapshot(&device).await?;
        let current = snapshot.current_background()?.to_owned();
        let mut items = Vec::new();
        for background in snapshot.backgrounds {
            let photo = luma::is_photo(&background.id);
            let black = if photo { self.black(&background.id).await } else { None };
            items.push(Wallpaper {
                current: background.id == current,
                removable: photo,
                black,
                id: background.id,
                name: background.name,
            });
        }
        let photos = items.iter().filter(|item| item.removable).count();
        let missing_copies =
            items.iter().filter(|item| item.removable && !self.originals.has(&item.id)).count();
        Ok(Gallery { items, photos, limit: MAX_PHOTOS, missing_copies })
    }

    pub async fn thumbnail(&self, id: &str) -> Result<Vec<u8>> {
        let (client, device) = self.paired().await?;
        client.thumbnail(&device, id).await
    }

    /// Copia para este computador as fotos que ainda só existem na TV.
    pub async fn copy_originals(&self) -> Result<()> {
        let host = self.host().await?;
        let (client, device) = self.paired().await?;
        let mut result = Ok(());
        for background in client.snapshot(&device).await?.backgrounds {
            if luma::is_photo(&background.id) {
                // Uma foto que falha não pode impedir a cópia das seguintes.
                if let Err(error) = self.originals.fetch(host, &background.id).await {
                    result = Err(error);
                }
            }
        }
        result
    }

    pub async fn open_image(&self, path: &Path) -> Result<Opened> {
        let image = self.image(path).await?;
        blocking(move || images::open(&image)).await
    }

    pub async fn measure(&self, path: &Path, crop: Crop) -> Result<Measured> {
        let image = self.image(path).await?;
        blocking(move || images::measure(&image, crop)).await
    }

    pub async fn add_background(&self, path: &Path, crop: Crop, accept_untested: bool) -> Result<()> {
        let image = self.image(path).await?;
        let jpeg = blocking(move || images::crop(&image, crop)).await?;
        let _writing = self.writing.lock().await;
        let (client, device) = self.paired().await?;
        let snapshot = client.snapshot(&device).await?;
        supported(&snapshot, accept_untested)?;
        let known: Vec<String> = snapshot.backgrounds.iter().map(|item| item.id.clone()).collect();
        if known.iter().filter(|id| luma::is_photo(id)).count() >= MAX_PHOTOS {
            return Err(Error::Invalid("A galeria da TV está cheia. Remova um fundo antes."));
        }
        let change = Change::BackgroundAdded { id: None, known: known.clone() };
        let mut entry = self.history.record(change, &snapshot.version.number, &snapshot.settings)?;
        let id = match self.send_photo(&client, &device, jpeg).await {
            Ok(id) => id,
            Err(error) => {
                if matches!(error, Error::Refused(_) | Error::NotPaired) {
                    self.history.discard(entry.id);
                }
                return Err(error);
            }
        };
        entry.change = Change::BackgroundAdded { id: Some(id), known };
        self.finish(&mut entry, State::Applied)
    }

    /// Sem cópia local de todas as fotos, não remove nenhuma.
    pub async fn remove_backgrounds(&self, ids: Vec<String>, accept_untested: bool) -> Result<()> {
        if !ids.iter().all(|id| luma::is_photo(id)) {
            return Err(Error::Invalid("O fundo que vem com o Luma só sai pelo controle, na TV."));
        }
        if ids.is_empty() {
            return Ok(());
        }
        let _writing = self.writing.lock().await;
        let host = self.host().await?;
        let (client, device) = self.paired().await?;
        let snapshot = client.snapshot(&device).await?;
        supported(&snapshot, accept_untested)?;
        if !ids.iter().all(|id| snapshot.has_background(id)) {
            return Err(Error::Conflict);
        }
        for id in &ids {
            self.originals.fetch(host, id).await?;
        }
        let change = Change::BackgroundsRemoved { ids: ids.clone() };
        let mut entry = self.history.record(change, &snapshot.version.number, &snapshot.settings)?;
        match delete_photos(&client, &device, snapshot, &ids).await {
            Ok(()) => self.finish(&mut entry, State::Applied),
            Err(error) => {
                // Uma recusa no meio do lote deixa parte removida: aí o registro fica.
                if ids.len() == 1 && matches!(error, Error::Refused(_) | Error::NotPaired) {
                    self.history.discard(entry.id);
                }
                Err(error)
            }
        }
    }

    pub async fn set_greeting(&self, name: &str, accept_untested: bool) -> Result<()> {
        let after = name.trim().to_owned();
        if after.chars().count() > GREETING || after.chars().any(char::is_control) {
            return Err(Error::Invalid("O nome pode ter até 24 caracteres."));
        }
        let _writing = self.writing.lock().await;
        let (client, device) = self.paired().await?;
        let snapshot = client.snapshot(&device).await?;
        supported(&snapshot, accept_untested)?;
        let before = snapshot.greeting()?.to_owned();
        if before == after {
            return Ok(());
        }
        let change = Change::Greeting { before, after: after.clone() };
        let mut entry = self.history.record(change, &snapshot.version.number, &snapshot.settings)?;
        match write_greeting(&client, &device, snapshot, &after).await {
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
        entry.settings_before_undo = Some(snapshot.settings.clone());
        match entry.change.clone() {
            Change::Rotation { before, after } => {
                let current = Rotation::of(&snapshot.settings)?;
                if current != before {
                    if current != after && !force {
                        return Err(Error::Conflict);
                    }
                    self.history.save(&entry)?;
                    write_rotation(&client, &device, snapshot, before).await?;
                }
            }
            Change::BackgroundAdded { id, known } => {
                let added = match id {
                    Some(id) => Some(id).filter(|id| snapshot.has_background(id)),
                    None => only_new(&snapshot, &known)?,
                };
                if let Some(id) = added {
                    self.originals.fetch(self.host().await?, &id).await?;
                    self.history.save(&entry)?;
                    delete_photos(&client, &device, snapshot, &[id]).await?;
                }
            }
            Change::BackgroundsRemoved { ids } => {
                let mut ids = ids;
                for position in 0..ids.len() {
                    let id = &ids[position];
                    if snapshot.has_background(id) {
                        continue;
                    }
                    let jpeg = self.originals.get(id).ok_or(Error::Backup)?;
                    // O id novo é salvo a cada foto: se cair no meio, desfazer de novo não duplica.
                    ids[position] = self.send_photo(&client, &device, jpeg).await?;
                    entry.change = Change::BackgroundsRemoved { ids: ids.clone() };
                    self.history.save(&entry)?;
                }
            }
            Change::Greeting { before, after } => {
                let current = snapshot.greeting()?;
                if current != before {
                    if current != after && !force {
                        return Err(Error::Conflict);
                    }
                    self.history.save(&entry)?;
                    write_greeting(&client, &device, snapshot, &before).await?;
                }
            }
            Change::WidgetPlaced { widget, before, after, .. } => {
                let undo = Undo { client: &client, device: &device, snapshot: &snapshot, entry: &entry, force };
                self.undo_place(undo, &widget, before, after).await?;
            }
            Change::WidgetWeather { widget, before, after } => {
                let undo = Undo { client: &client, device: &device, snapshot: &snapshot, entry: &entry, force };
                self.undo_weather(undo, &widget, &before, &after).await?;
            }
            Change::Content { topic, before, after } => {
                let undo = Undo { client: &client, device: &device, snapshot: &snapshot, entry: &entry, force };
                self.undo_content(undo, topic, before.as_ref(), &after).await?;
            }
        }
        self.finish(&mut entry, State::Undone)
    }

    /// Envia, guarda a cópia com o id novo e confere que a foto entrou na galeria.
    async fn send_photo(&self, client: &LumaClient, device: &str, jpeg: Vec<u8>) -> Result<String> {
        let id = client.add_photo(device, jpeg.clone()).await?;
        self.originals.put(&id, &jpeg)?;
        if client.snapshot(device).await?.has_background(&id) { Ok(id) } else { Err(Error::NotApplied) }
    }

    async fn black(&self, id: &str) -> Option<u8> {
        if let Some(black) = self.measured.lock().await.get(id) {
            return Some(*black);
        }
        let bytes = self.originals.get(id)?;
        let black = blocking(move || images::black_of(&bytes)).await.ok()?;
        self.measured.lock().await.insert(id.into(), black);
        Some(black)
    }

    async fn image(&self, path: &Path) -> Result<Arc<RgbImage>> {
        // A data entra na conta: a mesma imagem pode ter sido editada e salva por cima.
        let modified = tokio::fs::metadata(path).await.ok().and_then(|file| file.modified().ok());
        let mut opened = self.opened.lock().await;
        if let Some((.., image)) =
            opened.as_ref().filter(|(known, at, _)| known == path && *at == modified)
        {
            return Ok(image.clone());
        }
        let source = path.to_owned();
        let image = Arc::new(blocking(move || images::load(&source)).await?);
        *opened = Some((path.to_owned(), modified, image.clone()));
        Ok(image)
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

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| Error::Invalid("Não foi possível processar a imagem."))?
}

/// A única foto que não existia antes. Mais de uma: não dá para saber qual é a do app.
fn only_new(snapshot: &Snapshot, known: &[String]) -> Result<Option<String>> {
    let mut new = snapshot.backgrounds.iter().filter(|item| !known.contains(&item.id));
    let first = new.next().map(|item| item.id.clone());
    if new.next().is_some() { Err(Error::Conflict) } else { Ok(first) }
}

/// O Luma não apaga o fundo em uso: antes, passa para o seguinte que vai ficar.
async fn delete_photos(
    client: &LumaClient,
    device: &str,
    mut snapshot: Snapshot,
    ids: &[String],
) -> Result<()> {
    let current = snapshot.current_background()?;
    if ids.iter().any(|id| id == current) {
        let list = &snapshot.backgrounds;
        let position = list.iter().position(|item| item.id == current).unwrap_or(0);
        let next = (1..=list.len())
            .filter_map(|step| list.get((position + step) % list.len()))
            .find(|item| !ids.contains(&item.id))
            .ok_or(Error::Invalid("A TV precisa ficar com pelo menos um fundo."))?
            .id
            .clone();
        snapshot.settings.insert("background".into(), next.into());
        client.save_settings(device, "background", &snapshot.settings).await?;
    }
    for id in ids {
        client.delete_photo(device, id).await?;
    }
    let now = client.snapshot(device).await?;
    if ids.iter().any(|id| now.has_background(id)) { Err(Error::NotApplied) } else { Ok(()) }
}

async fn write_greeting(
    client: &LumaClient,
    device: &str,
    mut snapshot: Snapshot,
    name: &str,
) -> Result<()> {
    snapshot.settings.insert("greeting_name".into(), name.into());
    client.save_settings(device, "greeting_name", &snapshot.settings).await?;
    if client.snapshot(device).await?.greeting()? == name { Ok(()) } else { Err(Error::NotApplied) }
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
