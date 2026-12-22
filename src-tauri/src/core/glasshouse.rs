//! Leitura da RAM pelo Glasshouse, só com o token de leitura.
use serde::Serialize;
use serde_json::Value;
use std::net::SocketAddr;

pub const PORT: u16 = 8080;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Memory {
    pub available_mb: u64,
    pub total_mb: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Glasshouse {
    Ready { memory: Memory },
    /// Nenhum token de leitura no chaveiro.
    NoToken,
    TokenRefused,
    Stopped,
}

pub async fn read(address: SocketAddr, token: Option<&str>) -> Glasshouse {
    let Some(token) = token else { return Glasshouse::NoToken };
    let Ok(http) = super::luma::http() else { return Glasshouse::Stopped };
    let sent = http.get(format!("http://{address}/api/stats")).bearer_auth(token).send().await;
    let Ok(response) = sent else { return Glasshouse::Stopped };
    if matches!(response.status().as_u16(), 401 | 403) {
        return Glasshouse::TokenRefused;
    }
    let memory = async {
        let bytes = super::luma::body(response).await.ok()?;
        let stats: Value = serde_json::from_slice(&bytes).ok()?;
        let read = |name| stats.get("mem")?.get(name)?.as_u64();
        let (available, total) = (read("avail")?, read("total")?);
        (total > 0 && available <= total)
            .then_some(Memory { available_mb: available / 1024, total_mb: total / 1024 })
    };
    memory.await.map_or(Glasshouse::Stopped, |memory| Glasshouse::Ready { memory })
}
