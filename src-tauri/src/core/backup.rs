//! Histórico das mudanças. Cada entrada guarda o estado anterior antes de a TV ser alterada.
use super::{
    Error, Result,
    config::write_private,
    content::Topic,
    luma::{Place, Rotation, Weather},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

const KEEP: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Enviada, sem confirmação da TV. Pode ou não ter valido.
    Pending,
    Applied,
    Undone,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Change {
    Rotation { before: Rotation, after: Rotation },
    /// `id` é `None` enquanto a TV não confirma qual foto entrou.
    BackgroundAdded { id: Option<String>, known: Vec<String> },
    /// As fotos ficam em `originals`, com os mesmos ids.
    BackgroundsRemoved { ids: Vec<String> },
    Greeting { before: String, after: String },
    WidgetPlaced { widget: Value, name: Option<String>, before: Place, after: Place },
    WidgetWeather { widget: Value, before: Weather, after: Weather },
    /// `before` é `None` quando o widget não existia.
    Content { topic: Topic, before: Option<Value>, after: Value },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub id: u64,
    /// Segundos desde 1970.
    pub at: u64,
    pub state: State,
    pub change: Change,
    pub luma_version: String,
    /// Todos os ajustes do Luma antes da mudança.
    pub settings: Map<String, Value>,
    /// E antes de desfazer, se foi desfeita.
    #[serde(default)]
    pub settings_before_undo: Option<Map<String, Value>>,
}

/// O que a interface mostra, sem os ajustes completos.
#[derive(Clone, Debug, Serialize)]
pub struct Summary {
    pub id: u64,
    pub at: u64,
    pub state: State,
    pub change: Change,
}

pub struct History {
    directory: PathBuf,
}

impl History {
    pub fn new(directory: PathBuf) -> Self {
        Self { directory }
    }

    pub fn record(
        &self,
        change: Change,
        luma_version: &str,
        settings: &Map<String, Value>,
    ) -> Result<Entry> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_| Error::Backup)?;
        let mut id = u64::try_from(now.as_millis()).map_err(|_| Error::Backup)?;
        while self.path(id).exists() {
            id += 1;
        }
        let entry = Entry {
            id,
            at: now.as_secs(),
            state: State::Pending,
            change,
            luma_version: luma_version.into(),
            settings: settings.clone(),
            settings_before_undo: None,
        };
        self.save(&entry)?;
        // Só conta como cópia o que dá para ler de volta.
        if self.get(id)?.settings != *settings {
            return Err(Error::Backup);
        }
        self.prune();
        Ok(entry)
    }

    pub fn save(&self, entry: &Entry) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(entry).map_err(|_| Error::Backup)?;
        write_private(&self.path(entry.id), &bytes).map_err(|_| Error::Backup)
    }

    pub fn get(&self, id: u64) -> Result<Entry> {
        let bytes = fs::read(self.path(id)).map_err(|_| Error::Backup)?;
        serde_json::from_slice(&bytes).map_err(|_| Error::Backup)
    }

    /// Para uma mudança que a TV recusou: nada aconteceu, nada a desfazer.
    pub fn discard(&self, id: u64) {
        let _ = fs::remove_file(self.path(id));
    }

    /// Da mais nova para a mais antiga.
    pub fn list(&self, limit: usize) -> Vec<Summary> {
        let ids = self.ids();
        ids.into_iter()
            .rev()
            .filter_map(|id| self.get(id).ok())
            .take(limit)
            .map(|e| Summary { id: e.id, at: e.at, state: e.state, change: e.change })
            .collect()
    }

    fn ids(&self) -> Vec<u64> {
        let mut ids: Vec<u64> = fs::read_dir(&self.directory)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|file| file.file_name().to_str()?.strip_suffix(".json")?.parse().ok())
            .collect();
        ids.sort_unstable();
        ids
    }

    fn prune(&self) {
        let ids = self.ids();
        for id in ids.iter().take(ids.len().saturating_sub(KEEP)) {
            self.discard(*id);
        }
    }

    fn path(&self, id: u64) -> PathBuf {
        self.directory.join(format!("{id}.json"))
    }
}
