//! Busca de séries no TVmaze. Só o texto digitado sai do computador.
use super::{Error, Result, luma};
use serde::Serialize;
use serde_json::Value;

pub const API: &str = "https://api.tvmaze.com";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Found {
    pub id: u32,
    pub name: String,
    pub year: Option<String>,
    pub channel: Option<String>,
    pub ended: bool,
}

/// `date` é `None` sem data anunciada.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Episode {
    pub date: Option<String>,
    pub season: Option<u32>,
    pub number: Option<u32>,
    pub ended: bool,
}

pub fn episode(show: &Value) -> Episode {
    let next = show.pointer("/_embedded/nextepisode");
    let count = |key| next?.get(key)?.as_u64().and_then(|n| u32::try_from(n).ok());
    Episode {
        date: next.and_then(|e| e.get("airdate")?.as_str()).filter(|d| !d.is_empty()).map(str::to_owned),
        season: count("season"),
        number: count("number"),
        ended: show.get("status").and_then(Value::as_str) == Some("Ended"),
    }
}

pub async fn search(api: &str, text: &str) -> Result<Vec<Found>> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 80 {
        return Err(Error::Invalid("Digite o nome da série."));
    }
    let request = luma::http()?.get(format!("{api}/search/shows")).query(&[("q", text)]);
    let body = read(request).await?;
    Ok(body.as_array().ok_or(Error::Search)?.iter().filter_map(|row| found(row.get("show")?)).collect())
}

/// O mesmo que o widget vai ler na TV.
pub async fn show(api: &str, id: u32) -> Result<Value> {
    read(luma::http()?.get(format!("{api}/shows/{id}?embed=nextepisode"))).await
}

async fn read(request: reqwest::RequestBuilder) -> Result<Value> {
    let response = request.send().await.map_err(|_| Error::Search)?;
    if !response.status().is_success() {
        return Err(Error::Search);
    }
    let bytes = luma::body(response).await.map_err(|_| Error::Search)?;
    serde_json::from_slice(&bytes).map_err(|_| Error::Search)
}

fn found(show: &Value) -> Option<Found> {
    let text = |value: Option<&Value>| value.and_then(Value::as_str).map(str::to_owned);
    let channel = ["webChannel", "network"].iter().find_map(|key| text(show.get(key)?.get("name")));
    Some(Found {
        id: u32::try_from(show.get("id")?.as_u64()?).ok()?,
        name: text(show.get("name"))?,
        year: text(show.get("premiered")).and_then(|date| date.get(..4).map(str::to_owned)),
        channel,
        ended: show.get("status").and_then(Value::as_str) == Some("Ended"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn aceita_serie_sem_canal_nem_estreia() {
        let bare = json!({ "id": 7, "name": "X", "premiered": null, "network": null, "webChannel": null, "status": "Ended" });
        let expected = Found { id: 7, name: "X".into(), year: None, channel: None, ended: true };
        assert_eq!(found(&bare), Some(expected));
        let full = json!({ "id": 8, "name": "Y", "premiered": "2023-05-05", "webChannel": { "name": "Z" } });
        assert_eq!(found(&full).and_then(|f| f.year), Some("2023".into()));
        assert_eq!(found(&json!({ "name": "sem id" })), None);
    }
}
