//! O que o app entende do estado do Luma: versão, rodízio e fundos.
use super::{TESTED, Widget};
use crate::core::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Version {
    pub number: String,
    pub tested: bool,
}

/// O rodízio de fundos. `minutes` é `None` nas versões do Luma sem escolha de intervalo (até a 3.26.0).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rotation {
    pub enabled: bool,
    pub minutes: Option<u16>,
}

impl Rotation {
    pub const MINUTES: [u16; 8] = [1, 5, 15, 30, 60, 180, 360, 1440];

    pub fn validate(self) -> Result<Self> {
        if self.minutes.is_none_or(|minutes| Self::MINUTES.contains(&minutes)) {
            Ok(self)
        } else {
            Err(Error::Invalid("Escolha um dos intervalos que o Luma oferece."))
        }
    }

    pub fn of(settings: &Map<String, Value>) -> Result<Self> {
        let enabled =
            settings.get("wallpaper_cycle").and_then(Value::as_bool).ok_or(Error::Format)?;
        let minutes = match settings.get("wallpaper_interval_minutes") {
            None | Some(Value::Null) => None,
            Some(value) => {
                Some(value.as_u64().and_then(|m| u16::try_from(m).ok()).ok_or(Error::Format)?)
            }
        };
        Ok(Self { enabled, minutes })
    }

    pub fn apply(self, settings: &mut Map<String, Value>) {
        settings.insert("wallpaper_cycle".into(), self.enabled.into());
        if let Some(minutes) = self.minutes {
            settings.insert("wallpaper_interval_minutes".into(), minutes.into());
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Background {
    pub id: String,
    /// Vazio nas fotos do usuário.
    #[serde(default)]
    pub name: String,
}

/// O que o app usa da resposta de `/api/settings`. O resto é preservado em `settings`.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub settings: Map<String, Value>,
    pub version: Version,
    pub backgrounds: Vec<Background>,
    pub widgets: Vec<Widget>,
}

impl Snapshot {
    pub fn parse(mut body: Value) -> Result<Self> {
        let number = body
            .get("runtime")
            .and_then(Value::as_str)
            .and_then(|runtime| runtime.strip_prefix("Luma "))
            .and_then(|rest| rest.split_whitespace().next())
            .ok_or(Error::Format)?
            .to_owned();
        let Some(Value::Object(settings)) = body.get_mut("settings").map(Value::take) else {
            return Err(Error::Format);
        };
        let backgrounds = match body.get_mut("backgrounds").map(Value::take) {
            Some(list) => serde_json::from_value(list).map_err(|_| Error::Format)?,
            None => vec![],
        };
        let widgets = match body.get_mut("widgets").map(Value::take) {
            Some(list) => Widget::list(list)?,
            None => vec![],
        };
        let tested = TESTED.contains(&number.as_str());
        Ok(Self { settings, version: Version { number, tested }, backgrounds, widgets })
    }

    /// O nome que vem depois de "Bom dia". Vazio: saudação sem nome.
    pub fn greeting(&self) -> Result<&str> {
        self.settings.get("greeting_name").and_then(Value::as_str).ok_or(Error::Format)
    }

    pub fn current_background(&self) -> Result<&str> {
        self.settings.get("background").and_then(Value::as_str).ok_or(Error::Format)
    }

    pub fn widget(&self, id: &Value) -> Result<&Widget> {
        self.widgets.iter().find(|widget| widget.id == *id).ok_or(Error::Conflict)
    }

    pub fn has_background(&self, id: &str) -> bool {
        self.backgrounds.iter().any(|item| item.id == id)
    }
}
