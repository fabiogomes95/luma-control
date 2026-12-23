//! Widgets, datas e séries. Tudo o que é Lua passa pelo motor da TV antes de ser salvo.
use super::{Service, supported};
use crate::core::{
    Error, Result,
    backup::{Change, Entry, State},
    content::{self, DateItem, Item, Show, Topic},
    luma::{LumaClient, Place, Snapshot, Weather, Widget},
    tvmaze::{self, Episode, Found},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::time::Duration;

/// Limite do Luma para os dados de teste.
const SAMPLE: usize = 65_536;
/// Tentativas até a listagem geral da TV mostrar o que foi salvo.
const CATCH_UP: usize = 15;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(tag = "to", rename_all = "snake_case")]
pub enum Target {
    At { column: u8, row: u8 },
    /// Onde estava, se couber; senão, no primeiro espaço livre.
    Anywhere,
    Hidden,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Content<T> {
    pub items: Vec<T>,
    /// `None` quando o widget ainda não existe.
    pub revision: Option<String>,
    /// Existe um widget com esse papel, mas não foi este app que escreveu.
    pub foreign: bool,
    pub shown: bool,
}

struct Located {
    revision: String,
    source: Value,
    shown: bool,
}

/// Quem pediu, de onde e com qual registro: o que todo desfazer precisa.
pub(super) struct Undo<'a> {
    pub client: &'a LumaClient,
    pub device: &'a str,
    pub snapshot: &'a Snapshot,
    pub entry: &'a Entry,
    pub force: bool,
}

impl Service {
    pub async fn widgets(&self) -> Result<Vec<Widget>> {
        let (client, device) = self.paired().await?;
        Ok(client.snapshot(&device).await?.widgets)
    }

    pub async fn arrange_widget(&self, id: Value, target: Target, accept_untested: bool) -> Result<()> {
        let _writing = self.writing.lock().await;
        let (client, device) = self.paired().await?;
        let snapshot = client.snapshot(&device).await?;
        supported(&snapshot, accept_untested)?;
        let widget = snapshot.widget(&id)?;
        let before = widget.place;
        let at = |column, row| Place { present: true, column, row };
        let after = match target {
            Target::Hidden => Place { present: false, ..before },
            Target::At { column, row } => at(column, row),
            Target::Anywhere if before.present => before,
            Target::Anywhere if widget.fits(&snapshot.widgets, before.column, before.row) => {
                at(before.column, before.row)
            }
            Target::Anywhere => {
                let (column, row) = widget
                    .free_spot(&snapshot.widgets)
                    .ok_or(Error::Invalid("Não há espaço para este widget. Desligue ou mova outro."))?;
                at(column, row)
            }
        };
        if before == after {
            return Ok(());
        }
        check_room(widget, &snapshot.widgets, after)?;
        let change =
            Change::WidgetPlaced { widget: id.clone(), name: widget.name.clone(), before, after };
        let mut entry = self.history.record(change, &snapshot.version.number, &snapshot.settings)?;
        let result = write_place(&client, &device, &id, before, after).await;
        self.settle(&mut entry, result)
    }

    pub async fn set_weather(&self, id: Value, after: Weather, accept_untested: bool) -> Result<()> {
        let _writing = self.writing.lock().await;
        let (client, device) = self.paired().await?;
        let snapshot = client.snapshot(&device).await?;
        supported(&snapshot, accept_untested)?;
        let before = snapshot.widget(&id)?.weather.clone().ok_or(Error::Conflict)?;
        if before == after {
            return Ok(());
        }
        let change = Change::WidgetWeather { widget: id.clone(), before, after: after.clone() };
        let mut entry = self.history.record(change, &snapshot.version.number, &snapshot.settings)?;
        let result = write_weather(&client, &device, &id, &after).await;
        self.settle(&mut entry, result)
    }

    pub async fn dates(&self) -> Result<Content<DateItem>> {
        self.content().await
    }

    pub async fn shows(&self) -> Result<Content<Show>> {
        self.content().await
    }

    pub async fn save_dates(
        &self,
        items: Vec<DateItem>,
        revision: Option<String>,
        force: bool,
        accept_untested: bool,
    ) -> Result<()> {
        DateItem::check(&items)?;
        self.save_content(&items, revision, String::new(), force, accept_untested).await
    }

    pub async fn save_shows(
        &self,
        items: Vec<Show>,
        revision: Option<String>,
        force: bool,
        accept_untested: bool,
    ) -> Result<()> {
        Show::check(&items)?;
        let sample = self.sample(&items).await?;
        self.save_content(&items, revision, sample, force, accept_untested).await
    }

    pub async fn search_shows(&self, text: &str) -> Result<Vec<Found>> {
        tvmaze::search(&self.ports.tvmaze, text).await
    }

    pub async fn next_episode(&self, id: u32) -> Result<Episode> {
        Ok(tvmaze::episode(&tvmaze::show(&self.ports.tvmaze, id).await?))
    }

    /// Os dados reais de cada série, para o teste na TV valer pelo que ela vai mostrar.
    async fn sample(&self, shows: &[Show]) -> Result<String> {
        if shows.is_empty() {
            return Ok(String::new());
        }
        let mut feeds = Map::new();
        for show in shows {
            feeds.insert(content::feed_key(show.id), tvmaze::show(&self.ports.tvmaze, show.id).await?);
        }
        let sample = json!({ "feeds": feeds }).to_string();
        if sample.len() > SAMPLE { Err(Error::Search) } else { Ok(sample) }
    }

    async fn content<T: Item>(&self) -> Result<Content<T>> {
        let (client, device) = self.paired().await?;
        let snapshot = client.snapshot(&device).await?;
        let found = locate(&client, &device, &snapshot, T::TOPIC).await?;
        let items = found.as_ref().and_then(|found| content::read(code(&found.source)));
        Ok(Content {
            foreign: found.is_some() && items.is_none(),
            items: items.unwrap_or_default(),
            shown: found.as_ref().is_some_and(|found| found.shown),
            revision: found.map(|found| found.revision),
        })
    }

    async fn save_content<T: Item>(
        &self,
        items: &[T],
        revision: Option<String>,
        sample: String,
        force: bool,
        accept_untested: bool,
    ) -> Result<()> {
        let after = T::source(items)?;
        let _writing = self.writing.lock().await;
        let (client, device) = self.paired().await?;
        let snapshot = client.snapshot(&device).await?;
        supported(&snapshot, accept_untested)?;
        let found = locate(&client, &device, &snapshot, T::TOPIC).await?;
        let current = found.as_ref().map(|found| found.revision.clone());
        if current != revision && !force {
            return Err(Error::Conflict);
        }
        let before = found.map(|found| found.source);
        if let Some(before) = &before {
            if !content::safe_to_keep(before) {
                return Err(Error::Invalid(
                    "O widget atual usa endereços próprios e não pode ser copiado com segurança. Mude o nome dele na página do Luma antes.",
                ));
            }
            if code(before) == code(&after) {
                return Ok(());
            }
        }
        client.lua(&device, &json!({ "action": "preview", "source": after, "sample": sample })).await?;
        let change = Change::Content { topic: T::TOPIC, before, after: after.clone() };
        let mut entry = self.history.record(change, &snapshot.version.number, &snapshot.settings)?;
        let result = write_source(&client, &device, &after, current.as_deref()).await;
        self.settle(&mut entry, result)
    }

    pub(super) async fn undo_place(
        &self,
        undo: Undo<'_>,
        id: &Value,
        before: Place,
        after: Place,
    ) -> Result<()> {
        let widget = undo.snapshot.widget(id)?;
        if widget.place == before {
            return Ok(());
        }
        if widget.place != after && !undo.force {
            return Err(Error::Conflict);
        }
        check_room(widget, &undo.snapshot.widgets, before)?;
        self.history.save(undo.entry)?;
        write_place(undo.client, undo.device, id, widget.place, before).await
    }

    pub(super) async fn undo_weather(
        &self,
        undo: Undo<'_>,
        id: &Value,
        before: &Weather,
        after: &Weather,
    ) -> Result<()> {
        let current = undo.snapshot.widget(id)?.weather.as_ref().ok_or(Error::Conflict)?;
        if current == before {
            return Ok(());
        }
        if current != after && !undo.force {
            return Err(Error::Conflict);
        }
        self.history.save(undo.entry)?;
        write_weather(undo.client, undo.device, id, before).await
    }

    pub(super) async fn undo_content(
        &self,
        undo: Undo<'_>,
        topic: Topic,
        before: Option<&Value>,
        after: &Value,
    ) -> Result<()> {
        let found = locate(undo.client, undo.device, undo.snapshot, topic).await?;
        let current = found.as_ref().map(|found| code(&found.source));
        if current == before.map(code) {
            return Ok(());
        }
        if current != Some(code(after)) && !undo.force {
            return Err(Error::Conflict);
        }
        self.history.save(undo.entry)?;
        let revision = found.as_ref().map(|found| found.revision.as_str());
        match (before, revision) {
            (Some(before), _) => write_source(undo.client, undo.device, before, revision).await,
            (None, Some(revision)) => {
                let delete = json!({ "action": "delete", "revision": revision });
                let now = edit(undo.client, undo.device, &delete).await?;
                if now.iter().any(|w| w.revision.as_deref() == Some(revision)) {
                    Err(Error::NotApplied)
                } else {
                    Ok(())
                }
            }
            (None, None) => Ok(()),
        }
    }

    /// Recusa explícita: nada mudou, então o registro sai. Dúvida: ele fica, pendente.
    fn settle(&self, entry: &mut Entry, result: Result<()>) -> Result<()> {
        match result {
            Ok(()) => self.finish(entry, State::Applied),
            Err(error) => {
                if matches!(error, Error::Refused(_) | Error::NotPaired) {
                    self.history.discard(entry.id);
                }
                Err(error)
            }
        }
    }
}

fn code(source: &Value) -> &str {
    source.get("code").and_then(Value::as_str).unwrap_or_default()
}

/// Primeiro o que este app escreveu; sem ele, um com o mesmo nome.
async fn locate(
    client: &LumaClient,
    device: &str,
    snapshot: &Snapshot,
    topic: Topic,
) -> Result<Option<Located>> {
    let mut namesake = None;
    for widget in &snapshot.widgets {
        let Some(revision) = &widget.revision else { continue };
        let reply = client.lua(device, &json!({ "action": "read", "revision": revision })).await?;
        let source = reply.get("source").cloned().ok_or(Error::Format)?;
        let ours = match topic {
            Topic::Dates => content::read::<DateItem>(code(&source)).is_some(),
            Topic::Series => content::read::<Show>(code(&source)).is_some(),
        };
        let found = Located { revision: revision.clone(), source, shown: widget.place.present };
        if ours {
            return Ok(Some(found));
        }
        if namesake.is_none() && widget.name.as_deref() == Some(topic.widget_name()) {
            namesake = Some(found);
        }
    }
    Ok(namesake)
}

fn check_room(widget: &Widget, others: &[Widget], place: Place) -> Result<()> {
    if !place.present || widget.fits(others, place.column, place.row) {
        Ok(())
    } else {
        Err(Error::Invalid("O widget não cabe nesse lugar. Desligue ou mova o que está ali."))
    }
}

async fn write_place(
    client: &LumaClient,
    device: &str,
    id: &Value,
    from: Place,
    to: Place,
) -> Result<()> {
    let change = if to.present {
        let action = if from.present { "move" } else { "add" };
        json!({ "action": action, "widget": id, "column": to.column, "row": to.row })
    } else {
        json!({ "action": "remove", "widget": id })
    };
    client.change_widget(device, &change).await?;
    let now = client.snapshot(device).await?;
    if now.widget(id)?.place == to { Ok(()) } else { Err(Error::NotApplied) }
}

async fn write_weather(client: &LumaClient, device: &str, id: &Value, weather: &Weather) -> Result<()> {
    let mut change = serde_json::to_value(weather).map_err(|_| Error::Format)?;
    change["action"] = "weather".into();
    change["widget"] = id.clone();
    client.change_widget(device, &change).await?;
    let now = client.snapshot(device).await?;
    if now.widget(id)?.weather.as_ref() == Some(weather) { Ok(()) } else { Err(Error::NotApplied) }
}

/// Grava e devolve a lista nova. A de `/api/settings` se atualiza um pouco depois:
/// espera por ela, para a próxima leitura não usar uma revisão que já não existe.
async fn edit(client: &LumaClient, device: &str, command: &Value) -> Result<Vec<Widget>> {
    let mut reply = client.lua(device, command).await?;
    let now = Widget::list(reply.get_mut("widgets").map(Value::take).ok_or(Error::Format)?)?;
    for _ in 0..CATCH_UP {
        if client.snapshot(device).await?.widgets.iter().map(|w| &w.revision).eq(now.iter().map(|w| &w.revision)) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Ok(now)
}

/// Salva e confere na TV: o código lido de volta precisa ser o enviado.
async fn write_source(
    client: &LumaClient,
    device: &str,
    source: &Value,
    previous: Option<&str>,
) -> Result<()> {
    let save = json!({ "action": "save", "source": source, "previous": previous });
    for widget in edit(client, device, &save).await? {
        let Some(revision) = widget.revision else { continue };
        let reply = client.lua(device, &json!({ "action": "read", "revision": revision })).await?;
        if reply.get("source").map(code) == Some(code(source)) {
            return Ok(());
        }
    }
    Err(Error::NotApplied)
}
