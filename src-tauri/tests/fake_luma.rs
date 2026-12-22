//! O serviço contra um Luma e um Glasshouse falsos. Nunca usa a TV real.
#![allow(clippy::unwrap_used)]
use luma_control::core::{
    Error,
    backup::State,
    glasshouse::Glasshouse,
    luma::Rotation,
    secrets::{MemoryStore, Secret, SecretStore},
    service::{Link, Ports, Service},
};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

const KEY: &str = "Abcd1234.00ff";
const TOKEN: &str = "token-de-leitura-falso";

struct Tv {
    version: &'static str,
    settings: Value,
    writes: usize,
    ignore_writes: bool,
    refuse_writes: bool,
}

type Shared = Arc<Mutex<Tv>>;

async fn serve(tv: Shared) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let tv = tv.clone();
            tokio::spawn(async move {
                let mut bytes = vec![];
                let mut chunk = [0; 4096];
                let (head, body) = loop {
                    let n = stream.read(&mut chunk).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    bytes.extend_from_slice(&chunk[..n]);
                    let text = String::from_utf8_lossy(&bytes).into_owned();
                    let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                    let head = head.to_lowercase();
                    let length = head
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length: ")?.parse().ok())
                        .unwrap_or(0);
                    if body.len() >= length {
                        break (head, body.to_owned());
                    }
                };
                let (status, extra, reply) = answer(&tv, &head, &body);
                let text = format!(
                    "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n",
                    reply.len()
                );
                let _ = stream.write_all(text.as_bytes()).await;
                let _ = stream.write_all(&reply).await;
            });
        }
    });
    port
}

fn answer(tv: &Shared, head: &str, body: &str) -> (&'static str, String, Vec<u8>) {
    let mut tv = tv.lock().unwrap();
    let line = head.lines().next().unwrap();
    let reply = |status, value: Value| (status, String::new(), value.to_string().into_bytes());
    if line.starts_with("get /api/strings ") {
        return reply("200 OK", json!({ "pairIntro": "Abra o pareamento" }));
    }
    if line.starts_with("get /api/stats ") {
        return if head.contains(&format!("authorization: bearer {TOKEN}")) {
            reply("200 OK", json!({ "mem": { "total": 2_678_680, "avail": 819_200 } }))
        } else {
            reply("401 Unauthorized", json!({}))
        };
    }
    if line.starts_with("post") && !head.contains("x-luma-request: 1") {
        return reply("403 Forbidden", json!({ "error": "Invalid request" }));
    }
    if line.starts_with("post /api/pair ") {
        let pin = serde_json::from_str::<Value>(body).unwrap()["pin"] == "123456";
        return if pin {
            let cookie = format!("Set-Cookie: luma_device={KEY}; Path=/; HttpOnly\r\n");
            ("200 OK", cookie, b"{\"device\":\"Luma Control\"}".to_vec())
        } else {
            reply("403 Forbidden", json!({ "error": "PIN incorreto" }))
        };
    }
    if !head.contains(&format!("cookie: luma_device={}", KEY.to_lowercase())) {
        return reply("401 Unauthorized", json!({ "error": "Pair", "pair": true }));
    }
    if line.starts_with("get /api/settings ") {
        let runtime = format!("Luma {} · abc\nexe: /x", tv.version);
        return reply("200 OK", json!({ "runtime": runtime, "settings": tv.settings }));
    }
    if line.starts_with("post /api/settings?") {
        tv.writes += 1;
        if tv.refuse_writes {
            return reply("422 Unprocessable Content", json!({ "error": "Ajuste inválido" }));
        }
        if !tv.ignore_writes {
            tv.settings = serde_json::from_str(body).unwrap();
        }
        return reply("200 OK", json!({}));
    }
    if line.starts_with("get /api/preview.jpg?known=7 ") {
        return ("204 No Content", String::new(), vec![]);
    }
    if line.starts_with("get /api/preview.jpg") {
        let extra = "X-Luma-Frame: 7\r\nX-Luma-On-Screen: true\r\n".into();
        return ("200 OK", extra, vec![0xff, 0xd8, 1]);
    }
    reply("404 Not Found", json!({ "error": "Not found" }))
}

struct Lab {
    tv: Shared,
    secrets: Arc<MemoryStore>,
    service: Service,
    directory: tempfile::TempDir,
}

impl Lab {
    async fn new() -> Self {
        let tv = Arc::new(Mutex::new(Tv {
            version: "3.26.0",
            settings: json!({
                "wallpaper_cycle": true, "wallpaper_interval_minutes": 60, "campo_futuro": [1, 2],
            }),
            writes: 0,
            ignore_writes: false,
            refuse_writes: false,
        }));
        let port = serve(tv.clone()).await;
        let secrets = Arc::new(MemoryStore::default());
        let directory = tempfile::tempdir().unwrap();
        let service = open(&directory, &secrets, port);
        Self { tv, secrets, service, directory }
    }

    async fn paired() -> Self {
        let lab = Self::new().await;
        lab.service.pair("127.0.0.1", "123 456").await.unwrap();
        lab
    }

    fn files(&self) -> Vec<std::path::PathBuf> {
        let mut found = vec![];
        let mut pending = vec![self.directory.path().to_owned()];
        while let Some(directory) = pending.pop() {
            for file in std::fs::read_dir(directory).unwrap().flatten() {
                if file.path().is_dir() { pending.push(file.path()) } else { found.push(file.path()) }
            }
        }
        found
    }
}

fn open(directory: &tempfile::TempDir, secrets: &Arc<MemoryStore>, port: u16) -> Service {
    let path = directory.path();
    let ports = Ports { luma: port, glasshouse: port };
    Service::new(path.join("config"), path.join("data"), secrets.clone(), ports)
}

const FIFTEEN: Rotation = Rotation { enabled: true, minutes: Some(15) };

#[tokio::test]
async fn sem_endereco_nao_e_erro() {
    let lab = Lab::new().await;
    assert_eq!(lab.service.status().await.unwrap().link, Link::NotConfigured);
}

#[tokio::test]
async fn pareia_e_guarda_a_chave_so_no_chaveiro() {
    let lab = Lab::new().await;
    let wrong = lab.service.pair("127.0.0.1", "000000").await.unwrap_err();
    assert_eq!(wrong.to_string(), "PIN incorreto");
    assert_eq!(lab.service.status().await.unwrap().link, Link::NotConfigured);
    lab.service.pair("127.0.0.1", "123 456").await.unwrap();
    assert_eq!(lab.secrets.get(Secret::LumaDevice).unwrap().as_deref(), Some(KEY));
    let status = lab.service.status().await.unwrap();
    assert_eq!(status.link, Link::Online);
    assert!(status.version.unwrap().tested);
    lab.service.set_glasshouse_token(TOKEN).await.unwrap();
    lab.service.set_rotation(FIFTEEN, false).await.unwrap();
    for file in lab.files() {
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(!text.contains(KEY) && !text.contains(TOKEN), "{}", file.display());
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(file.metadata().unwrap().permissions().mode() & 0o077, 0);
    }
}

#[tokio::test]
async fn le_a_ram_e_distingue_token_ausente_e_recusado() {
    let lab = Lab::paired().await;
    let glasshouse = || async { lab.service.status().await.unwrap().glasshouse.unwrap() };
    assert_eq!(glasshouse().await, Glasshouse::NoToken);
    assert!(lab.service.set_glasshouse_token("token-errado-mas-longo").await.is_err());
    assert_eq!(glasshouse().await, Glasshouse::NoToken);
    lab.service.set_glasshouse_token(TOKEN).await.unwrap();
    assert!(matches!(glasshouse().await, Glasshouse::Ready { memory } if memory.available_mb == 800));
    lab.secrets.set(Secret::GlasshouseRead, "vencido-e-longo-o-bastante").unwrap();
    assert_eq!(glasshouse().await, Glasshouse::TokenRefused);
}

#[tokio::test]
async fn muda_e_desfaz_preservando_o_resto() {
    let lab = Lab::paired().await;
    let original = lab.tv.lock().unwrap().settings.clone();
    lab.service.set_rotation(FIFTEEN, false).await.unwrap();
    assert_eq!(lab.tv.lock().unwrap().settings["wallpaper_interval_minutes"], 15);
    assert_eq!(lab.tv.lock().unwrap().settings["campo_futuro"], json!([1, 2]));
    let entry = lab.service.history()[0];
    assert_eq!(entry.state, State::Applied);
    lab.service.undo(entry.id, false, false).await.unwrap();
    assert_eq!(lab.tv.lock().unwrap().settings, original);
    assert_eq!(lab.service.history()[0].state, State::Undone);
    let writes = lab.tv.lock().unwrap().writes;
    lab.service.undo(entry.id, false, false).await.unwrap();
    assert_eq!(lab.tv.lock().unwrap().writes, writes, "desfazer de novo não grava");
}

#[tokio::test]
async fn luma_sem_intervalo_so_liga_e_desliga() {
    let lab = Lab::paired().await;
    lab.tv.lock().unwrap().settings = json!({ "wallpaper_cycle": true, "outro": 1 });
    let rotation = lab.service.status().await.unwrap().rotation.unwrap();
    assert_eq!(rotation, Rotation { enabled: true, minutes: None });
    assert!(matches!(lab.service.set_rotation(FIFTEEN, false).await, Err(Error::Invalid(_))));
    assert_eq!(lab.tv.lock().unwrap().writes, 0);
    lab.service.set_rotation(Rotation { enabled: false, minutes: None }, false).await.unwrap();
    assert_eq!(lab.tv.lock().unwrap().settings, json!({ "wallpaper_cycle": false, "outro": 1 }));
    lab.service.undo(lab.service.history()[0].id, false, false).await.unwrap();
    assert_eq!(lab.tv.lock().unwrap().settings, json!({ "wallpaper_cycle": true, "outro": 1 }));
}

#[tokio::test]
async fn nao_atropela_mudanca_feita_na_tv() {
    let lab = Lab::paired().await;
    lab.service.set_rotation(FIFTEEN, false).await.unwrap();
    lab.tv.lock().unwrap().settings["wallpaper_interval_minutes"] = json!(180);
    let id = lab.service.history()[0].id;
    assert!(matches!(lab.service.undo(id, false, false).await, Err(Error::Conflict)));
    assert_eq!(lab.tv.lock().unwrap().settings["wallpaper_interval_minutes"], 180);
    lab.service.undo(id, true, false).await.unwrap();
    assert_eq!(lab.tv.lock().unwrap().settings["wallpaper_interval_minutes"], 60);
}

#[tokio::test]
async fn versao_desconhecida_nao_grava_sem_confirmar() {
    let lab = Lab::paired().await;
    lab.tv.lock().unwrap().version = "4.0.0";
    let result = lab.service.set_rotation(FIFTEEN, false).await;
    assert!(matches!(result, Err(Error::Untested(v)) if v == "4.0.0"));
    assert_eq!(lab.tv.lock().unwrap().writes, 0);
    lab.service.set_rotation(FIFTEEN, true).await.unwrap();
}

#[tokio::test]
async fn sem_copia_de_seguranca_nao_grava() {
    let lab = Lab::paired().await;
    std::fs::write(lab.directory.path().join("data"), "ocupa o lugar da pasta").unwrap();
    assert!(matches!(lab.service.set_rotation(FIFTEEN, false).await, Err(Error::Backup)));
    assert_eq!(lab.tv.lock().unwrap().writes, 0);
}

#[tokio::test]
async fn resultado_incerto_fica_no_historico_e_recusa_nao() {
    let lab = Lab::paired().await;
    lab.tv.lock().unwrap().refuse_writes = true;
    assert!(matches!(lab.service.set_rotation(FIFTEEN, false).await, Err(Error::Refused(_))));
    assert!(lab.service.history().is_empty());
    lab.tv.lock().unwrap().refuse_writes = false;
    lab.tv.lock().unwrap().ignore_writes = true;
    assert!(matches!(lab.service.set_rotation(FIFTEEN, false).await, Err(Error::NotApplied)));
    assert_eq!(lab.service.history()[0].state, State::Pending);
}

#[tokio::test]
async fn imagem_so_vem_quando_muda() {
    let lab = Lab::paired().await;
    let frame = lab.service.frame(None).await.unwrap().unwrap();
    assert!(frame.on_screen && frame.key == "7");
    assert!(lab.service.frame(Some("7")).await.unwrap().is_none());
}

#[tokio::test]
async fn tv_desligada_e_estado_normal_e_volta_sozinha() {
    let lab = Lab::paired().await;
    // A porta 9 da própria máquina não atende: conexão recusada na hora.
    let off = open(&lab.directory, &lab.secrets, 9);
    let status = off.status().await.unwrap();
    assert_eq!((status.link, status.glasshouse), (Link::Offline, None));
    assert!(matches!(off.set_rotation(FIFTEEN, false).await, Err(Error::Offline)));
    assert!(off.history().is_empty());
    assert_eq!(lab.service.status().await.unwrap().link, Link::Online);
}

#[tokio::test]
async fn aparelho_removido_na_tv_pede_novo_pareamento() {
    let lab = Lab::paired().await;
    lab.secrets.set(Secret::LumaDevice, "outra.chave").unwrap();
    assert_eq!(lab.service.status().await.unwrap().link, Link::NotPaired);
}
