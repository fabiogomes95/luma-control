//! Chamadas HTTP à página do Luma na TV, com limites de tempo e de tamanho.
use super::Snapshot;
use crate::core::{Error, Result};
use reqwest::{RequestBuilder, Response, StatusCode, header};
use serde_json::{Map, Value, json};
use std::{net::SocketAddr, time::Duration};

const CONNECT: Duration = Duration::from_secs(2);
const REQUEST: Duration = Duration::from_secs(8);
/// A TV prepara três versões da foto antes de responder.
const PHOTO: Duration = Duration::from_secs(65);
const MAX_BODY: usize = 4 * 1024 * 1024;
const COOKIE: &str = "luma_device=";

pub struct Frame {
    pub key: String,
    /// Falso quando outro app está na frente e a imagem é só a do Luma.
    pub on_screen: bool,
    pub jpeg: Vec<u8>,
}

#[derive(Clone)]
pub struct LumaClient {
    http: reqwest::Client,
    base: String,
}

impl LumaClient {
    pub fn new(address: SocketAddr) -> Result<Self> {
        Ok(Self { http: http()?, base: format!("http://{address}") })
    }

    /// Responde sem pareamento: serve para reconhecer um Luma na rede.
    pub async fn is_luma(&self) -> bool {
        let Ok(response) = self.http.get(format!("{}/api/strings", self.base)).send().await else {
            return false;
        };
        response.status().is_success()
            && body(response)
                .await
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                .is_some_and(|strings| strings.get("pairIntro").is_some())
    }

    /// Troca o PIN mostrado na TV pela chave deste computador.
    pub async fn pair(&self, pin: &str, name: &str) -> Result<String> {
        let request = self.post("/api/pair").json(&json!({ "pin": pin, "name": name }));
        let response = checked(request.send().await?).await?;
        response
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok()?.split(';').next()?.strip_prefix(COOKIE))
            .map(str::to_owned)
            .next()
            .ok_or(Error::Format)
    }

    pub async fn snapshot(&self, device: &str) -> Result<Snapshot> {
        let request = auth(self.http.get(format!("{}/api/settings", self.base)), device);
        parse(checked(request.send().await?).await?).await.and_then(Snapshot::parse)
    }

    /// `change` é o campo editado: o Luma ignora campos sensíveis que não foram citados.
    pub async fn save_settings(
        &self,
        device: &str,
        change: &str,
        settings: &Map<String, Value>,
    ) -> Result<()> {
        let request = self.post(&format!("/api/settings?change={change}")).json(settings);
        checked(auth(request, device).send().await?).await?;
        Ok(())
    }

    /// `None` quando a imagem é a mesma de `known`.
    pub async fn frame(&self, device: &str, known: Option<&str>) -> Result<Option<Frame>> {
        let mut url = format!("{}/api/preview.jpg", self.base);
        if let Some(known) = known.filter(|key| key.bytes().all(|b| b.is_ascii_digit())) {
            url = format!("{url}?known={known}");
        }
        let response = checked(auth(self.http.get(url), device).send().await?).await?;
        if response.status() == StatusCode::NO_CONTENT {
            return Ok(None);
        }
        let read = |name| response.headers().get(name).and_then(|v| v.to_str().ok());
        let key = read("x-luma-frame").ok_or(Error::Format)?.to_owned();
        let on_screen = read("x-luma-on-screen") == Some("true");
        let jpeg = body(response).await?;
        if !jpeg.starts_with(&[0xff, 0xd8]) {
            return Err(Error::Format);
        }
        Ok(Some(Frame { key, on_screen, jpeg }))
    }

    pub async fn thumbnail(&self, device: &str, id: &str) -> Result<Vec<u8>> {
        if !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return Err(Error::Format);
        }
        let request = self.http.get(format!("{}/api/thumbnail/{id}", self.base));
        let jpeg = body(checked(auth(request, device).send().await?).await?).await?;
        if jpeg.starts_with(&[0xff, 0xd8]) { Ok(jpeg) } else { Err(Error::Format) }
    }

    /// Envia um JPEG de 1920 × 1080 e devolve o id que a TV deu.
    pub async fn add_photo(&self, device: &str, jpeg: Vec<u8>) -> Result<String> {
        let request = self
            .post("/api/photo")
            .timeout(PHOTO)
            .header(header::CONTENT_TYPE, "image/jpeg")
            .body(jpeg);
        let reply = parse(checked(auth(request, device).send().await?).await?).await?;
        reply.get("id").and_then(Value::as_str).map(str::to_owned).ok_or(Error::Format)
    }

    pub async fn delete_photo(&self, device: &str, id: &str) -> Result<()> {
        let request = self.post("/api/photo/delete").json(&json!({ "id": id }));
        checked(auth(request, device).send().await?).await?;
        Ok(())
    }

    /// A TV ignora em silêncio um pedido que não cabe na tela: confira depois.
    pub async fn change_widget(&self, device: &str, change: &Value) -> Result<()> {
        checked(auth(self.post("/api/widgets").json(change), device).send().await?).await?;
        Ok(())
    }

    pub async fn lua(&self, device: &str, command: &Value) -> Result<Value> {
        parse(checked(auth(self.post("/api/lua").json(command), device).send().await?).await?).await
    }

    fn post(&self, route: &str) -> RequestBuilder {
        self.http.post(format!("{}{route}", self.base)).header("X-Luma-Request", "1")
    }
}

/// Sem proxy nem redirecionamento: a chave só pode ir para o endereço escolhido.
pub(crate) fn http() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(CONNECT)
        .timeout(REQUEST)
        .build()
        .map_err(|_| Error::Offline)
}

fn auth(request: RequestBuilder, device: &str) -> RequestBuilder {
    match header::HeaderValue::from_str(&format!("{COOKIE}{device}")) {
        Ok(mut value) => {
            value.set_sensitive(true);
            request.header(header::COOKIE, value)
        }
        Err(_) => request,
    }
}

async fn checked(response: Response) -> Result<Response> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    if status == StatusCode::UNAUTHORIZED {
        return Err(Error::NotPaired);
    }
    let reason = parse(response).await.ok();
    let reason = reason.as_ref().and_then(|body| body.get("error")?.as_str());
    Err(reason.map_or(Error::Format, |text| Error::Refused(text.chars().take(200).collect())))
}

async fn parse(response: Response) -> Result<Value> {
    serde_json::from_slice(&body(response).await?).map_err(|_| Error::Format)
}

pub(crate) async fn body(mut response: Response) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if bytes.len() + chunk.len() > MAX_BODY {
            return Err(Error::Format);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}
