//! Os widgets que o app escreve: datas e séries. A lista mora no próprio widget, num comentário,
//! para a TV ser a única fonte da verdade.
use super::{Error, Result};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};

const MARK: &str = "-- luma-control:";
const LIB: &str = include_str!("lua/lib.lua");
const NAME: usize = 32;
const MAX_DATES: usize = 20;
/// O Luma aceita três fontes por widget.
const MAX_SHOWS: usize = 3;
const SHOWS: &str = "https://api.tvmaze.com/shows/";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Topic {
    Dates,
    Series,
}

impl Topic {
    fn tag(self) -> &'static str {
        match self {
            Self::Dates => "dates",
            Self::Series => "series",
        }
    }

    pub fn widget_name(self) -> &'static str {
        match self {
            Self::Dates => "Próximas datas",
            Self::Series => "Próximos episódios",
        }
    }
}

pub trait Item: Clone + PartialEq + Serialize + DeserializeOwned + Send + Sync {
    const TOPIC: Topic;
    fn check(items: &[Self]) -> Result<()>;
    fn source(items: &[Self]) -> Result<Value>;
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DateItem {
    pub name: String,
    /// `AAAA-MM-DD`.
    pub date: String,
    pub yearly: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Show {
    pub id: u32,
    pub name: String,
}

impl Item for DateItem {
    const TOPIC: Topic = Topic::Dates;

    fn check(items: &[Self]) -> Result<()> {
        if items.len() > MAX_DATES {
            return Err(Error::Invalid("São no máximo 20 datas."));
        }
        for item in items {
            check_name(&item.name)?;
            parts(&item.date).ok_or(Error::Invalid("Escolha uma data válida."))?;
        }
        Ok(())
    }

    fn source(items: &[Self]) -> Result<Value> {
        let mut rows = Vec::new();
        for item in items {
            let (y, m, d) = parts(&item.date).ok_or(Error::Format)?;
            let name = quote(&item.name)?;
            rows.push(format!("{{name={name}, y={y}, m={m}, d={d}, yearly={}}}", item.yearly));
        }
        build(Self::TOPIC, items, &rows, include_str!("lua/dates.lua"), Map::new())
    }
}

impl Item for Show {
    const TOPIC: Topic = Topic::Series;

    fn check(items: &[Self]) -> Result<()> {
        if items.len() > MAX_SHOWS {
            return Err(Error::Invalid("O Luma aceita três séries por widget. Remova uma antes."));
        }
        for (position, item) in items.iter().enumerate() {
            check_name(&item.name)?;
            if items[..position].iter().any(|other| other.id == item.id) {
                return Err(Error::Invalid("Essa série já está na lista."));
            }
        }
        Ok(())
    }

    fn source(items: &[Self]) -> Result<Value> {
        let mut rows = Vec::new();
        let mut feeds = Map::new();
        for item in items {
            let key = feed_key(item.id);
            rows.push(format!("{{name={}, key=\"{key}\"}}", quote(&item.name)?));
            feeds.insert(key, json!({ "url": format!("{SHOWS}{}?embed=nextepisode", item.id) }));
        }
        build(Self::TOPIC, items, &rows, include_str!("lua/series.lua"), feeds)
    }
}

pub fn feed_key(id: u32) -> String {
    format!("show{id}")
}

/// `None` quando o widget não foi escrito por este app.
pub fn read<T: Item>(code: &str) -> Option<Vec<T>> {
    let rest = code.lines().next()?.strip_prefix(MARK)?.strip_prefix(T::TOPIC.tag())?;
    serde_json::from_str(rest.trim()).ok()
}

/// Um widget de fora só pode ser substituído se a cópia dele não levar segredo para o histórico.
pub fn safe_to_keep(source: &Value) -> bool {
    let ours = |url: &str| url.is_empty() || url.starts_with(SHOWS);
    let empty = |key: &str| source.get(key).is_none_or(|v| v.as_object().is_some_and(Map::is_empty));
    let feeds = source.get("feeds").and_then(Value::as_object);
    empty("actions")
        && empty("images")
        && source.get("url").and_then(Value::as_str).is_none_or(ours)
        && feeds.is_none_or(|feeds| {
            feeds.values().all(|feed| {
                feed.get("auth").is_none() && feed.get("url").and_then(Value::as_str).is_some_and(ours)
            })
        })
}

fn build<T: Item>(
    topic: Topic,
    items: &[T],
    rows: &[String],
    body: &str,
    feeds: Map<String, Value>,
) -> Result<Value> {
    let list = serde_json::to_string(items).map_err(|_| Error::Format)?;
    let rows = rows.join(", ");
    let code = format!("{MARK}{} {list}\n{LIB}local items = {{{rows}}}\n{body}", topic.tag());
    let mut source = json!({ "code": code, "url": "", "lan": false, "settings": "{}" });
    if !feeds.is_empty() {
        source["feeds"] = feeds.into();
    }
    Ok(source)
}

/// Sem caracteres de controle, um texto JSON também é um texto Lua válido.
fn quote(text: &str) -> Result<String> {
    serde_json::to_string(text).map_err(|_| Error::Format)
}

fn check_name(name: &str) -> Result<()> {
    if name.trim().is_empty() || name.chars().count() > NAME || name.chars().any(char::is_control) {
        Err(Error::Invalid("O nome precisa ter de 1 a 32 caracteres."))
    } else {
        Ok(())
    }
}

fn parts(date: &str) -> Option<(u16, u8, u8)> {
    let digits = |range| date.get(range).filter(|t: &&str| t.bytes().all(|b| b.is_ascii_digit()));
    if date.len() != 10 || date.as_bytes()[4] != b'-' || date.as_bytes()[7] != b'-' {
        return None;
    }
    let year: u16 = digits(0..4)?.parse().ok()?;
    let month: u8 = digits(5..7)?.parse().ok()?;
    let day: u8 = digits(8..10)?.parse().ok()?;
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let last = match month {
        2 => 28 + u8::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    (year >= 2000 && (1..=last).contains(&day)).then_some((year, month, day))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(name: &str, date: &str) -> DateItem {
        DateItem { name: name.into(), date: date.into(), yearly: false }
    }

    #[test]
    fn a_lista_volta_igual_do_widget() -> Result<()> {
        let items = vec![date(r#"Aniversário "da" Zé \ Cia"#, "2028-02-29")];
        DateItem::check(&items)?;
        let source = DateItem::source(&items)?;
        let code = source["code"].as_str().unwrap_or_default();
        assert_eq!(read::<DateItem>(code), Some(items));
        assert_eq!(read::<Show>(code), None);
        assert!(code.contains(r#"name="Aniversário \"da\" Zé \\ Cia""#));
        assert!(safe_to_keep(&source));
        Ok(())
    }

    /// O Lua do Luma não tem métodos de texto, como `nome:gsub()`: só a página dele acusaria.
    #[test]
    fn o_lua_so_usa_o_que_o_luma_oferece() {
        for body in [LIB, include_str!("lua/dates.lua"), include_str!("lua/series.lua")] {
            assert!(!body.contains(':'));
        }
    }

    #[test]
    fn recusa_datas_nomes_e_series_invalidas() {
        for bad in ["2027-02-29", "2027-13-01", "2027-1-1", "ontem", "2027-04-31", "+027-01-01"] {
            assert!(DateItem::check(&[date("x", bad)]).is_err(), "{bad}");
        }
        for bad in ["", "  ", "a\nb"] {
            assert!(DateItem::check(&[date(bad, "2027-01-01")]).is_err());
        }
        let show = |id| Show { id, name: "Série".into() };
        assert!(Show::check(&[show(1), show(1)]).is_err());
        assert!(Show::check(&[show(1), show(2), show(3), show(4)]).is_err());
        assert!(Show::check(&[show(1), show(2), show(3)]).is_ok());
    }

    #[test]
    fn nao_guarda_copia_de_widget_com_credencial() {
        for source in [
            json!({ "url": "http://10.0.0.9/?k=segredo" }),
            json!({ "feeds": { "a": { "url": format!("{SHOWS}1"), "auth": "chave" } } }),
            json!({ "actions": { "a": {} } }),
        ] {
            assert!(!safe_to_keep(&source));
        }
    }
}
