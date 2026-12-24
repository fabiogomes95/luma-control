//! Os widgets do Luma e o lugar deles na grade da TV.
use crate::core::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const COLUMNS: u8 = 6;
pub const ROWS: u8 = 4;

/// Um widget como a TV o lista. `id` é o identificador dela, repassado sem interpretar.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Widget {
    pub id: Value,
    /// Só nos personalizados.
    pub name: Option<String>,
    pub revision: Option<String>,
    pub number: u8,
    pub width: u8,
    pub height: u8,
    pub place: Place,
    pub weather: Option<Weather>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Place {
    pub present: bool,
    pub column: u8,
    pub row: u8,
}

/// Fora da tela, a posição guardada não importa.
impl PartialEq for Place {
    fn eq(&self, other: &Self) -> bool {
        self.present == other.present
            && (!self.present || (self.column, self.row) == (other.column, other.row))
    }
}

/// Aparência do clima. O local fica na página do Luma.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Weather {
    pub unit: String,
    pub style: String,
    pub small: bool,
    pub show_location: bool,
    pub show_icon: bool,
    pub icons: String,
}

#[derive(Deserialize)]
struct Row {
    widget: Value,
    lua: Option<Lua>,
    number: u8,
    present: bool,
    column: u8,
    row: u8,
    width: u8,
    height: u8,
    weather: Option<Weather>,
}

#[derive(Deserialize)]
struct Lua {
    name: String,
    revision: String,
}

impl Widget {
    pub fn list(rows: Value) -> Result<Vec<Self>> {
        let rows: Vec<Row> = serde_json::from_value(rows).map_err(|_| Error::Format)?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let (name, revision) = row.lua.map(|lua| (lua.name, lua.revision)).unzip();
                Self {
                    id: row.widget,
                    name,
                    revision,
                    number: row.number,
                    width: row.width,
                    height: row.height,
                    place: Place { present: row.present, column: row.column, row: row.row },
                    weather: row.weather,
                }
            })
            .collect())
    }

    pub fn fits(&self, others: &[Self], column: u8, row: u8) -> bool {
        let inside = column.checked_add(self.width).is_some_and(|end| end <= COLUMNS)
            && row.checked_add(self.height).is_some_and(|end| end <= ROWS);
        inside
            && !others.iter().filter(|other| other.place.present && other.id != self.id).any(|other| {
                column < other.place.column.saturating_add(other.width)
                    && other.place.column < column + self.width
                    && row < other.place.row.saturating_add(other.height)
                    && other.place.row < row + self.height
            })
    }

    pub fn free_spot(&self, others: &[Self]) -> Option<(u8, u8)> {
        (0..ROWS)
            .flat_map(|row| (0..COLUMNS).map(move |column| (column, row)))
            .find(|&(column, row)| self.fits(others, column, row))
    }
}
