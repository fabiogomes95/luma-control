//! O serviço contra um Luma e um Glasshouse falsos. Nunca usa a TV real.
#![allow(clippy::unwrap_used)]
use luma_control::core::{
    Error,
    backup::State,
    glasshouse::Glasshouse,
    images::Crop,
    content::{DateItem, Show},
    luma::{Rotation, Weather},
    secrets::{MemoryStore, Secret, SecretStore},
    service::{Link, Ports, Service, Target},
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
    photos: Vec<String>,
    widgets: Vec<Value>,
    /// A listagem geral demora um pouco a mostrar o que acabou de ser salvo.
    late: Option<Vec<Value>>,
    /// Fontes dos personalizados, por revisão.
    sources: Vec<(String, Value)>,
    /// A foto entra, mas a resposta se perde.
    lose_reply: bool,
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
    if line.starts_with("get /search/shows?q=silo ") {
        return reply("200 OK", json!([{ "score": 1, "show": { "id": 5, "name": "Silo" } }]));
    }
    if line.starts_with("get /shows/") {
        let episode = json!({ "season": 1, "number": 1, "airdate": "2030-01-02" });
        return reply("200 OK", json!({ "status": "Running", "_embedded": { "nextepisode": episode } }));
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
        let mut backgrounds = vec![json!({ "id": "midnight", "name": "Meia-noite" })];
        backgrounds.extend(tv.photos.iter().map(|id| json!({ "id": id, "name": "" })));
        let widgets = tv.late.take().unwrap_or_else(|| tv.widgets.clone());
        let runtime = format!("Luma {} · abc\nexe: /x", tv.version);
        return reply("200 OK", json!({ "runtime": runtime, "settings": tv.settings, "backgrounds": backgrounds, "widgets": widgets }));
    }
    if line.starts_with("post /api/widgets ") {
        return change_widget(&mut tv, &serde_json::from_str(body).unwrap());
    }
    if line.starts_with("post /api/lua ") {
        return lua(&mut tv, &serde_json::from_str(body).unwrap());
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
    if line.starts_with("post /api/photo ") {
        assert!(head.contains("content-type: image/jpeg"));
        tv.writes += 1;
        let id = photo(10 + tv.writes);
        tv.photos.push(id.clone());
        return if tv.lose_reply {
            ("200 OK", String::new(), b"cortado".to_vec())
        } else {
            reply("200 OK", json!({ "id": id }))
        };
    }
    if line.starts_with("post /api/photo/delete ") {
        let id = serde_json::from_str::<Value>(body).unwrap()["id"].as_str().unwrap().to_owned();
        if tv.settings["background"] == id.as_str() || !tv.photos.contains(&id) {
            return reply("422 Unprocessable Content", json!({ "error": "Reload the page." }));
        }
        tv.writes += 1;
        tv.photos.retain(|known| *known != id);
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

type Reply = (&'static str, String, Vec<u8>);

fn change_widget(tv: &mut Tv, change: &Value) -> Reply {
    tv.writes += 1;
    if !tv.ignore_writes {
        let row = tv.widgets.iter_mut().find(|row| row["widget"] == change["widget"]).unwrap();
        match change["action"].as_str().unwrap() {
            "remove" => row["present"] = false.into(),
            "weather" => {
                for key in ["unit", "style", "small", "show_location", "show_icon", "icons"] {
                    row["weather"][key] = change[key].clone();
                }
            }
            action => {
                assert_eq!(row["present"], action == "move");
                row["present"] = true.into();
                row["column"] = change["column"].clone();
                row["row"] = change["row"].clone();
            }
        }
    }
    ("200 OK", String::new(), b"{}".to_vec())
}

fn lua(tv: &mut Tv, command: &Value) -> Reply {
    let ok = |value: Value| ("200 OK", String::new(), value.to_string().into_bytes());
    let refused = |text| ("422 Unprocessable Content", String::new(), json!({ "error": text }).to_string().into_bytes());
    let at = |tv: &Tv, key: &str| tv.sources.iter().position(|(r, _)| command[key] == r.as_str());
    match command["action"].as_str().unwrap() {
        "preview" => {
            let source = &command["source"];
            if source["code"].as_str().unwrap().contains("recusar") {
                return refused("Erro no widget");
            }
            assert_eq!(source.get("feeds").is_some(), command["sample"] != "");
            ok(json!({ "rows": [] }))
        }
        "read" => match at(tv, "revision") {
            Some(position) => ok(json!({ "source": tv.sources[position].1 })),
            None => refused("Reload the page."),
        },
        "save" => {
            tv.writes += 1;
            tv.late = Some(tv.widgets.clone());
            let revision = format!("rev{:05}", tv.writes);
            let code = command["source"]["code"].as_str().unwrap();
            let name = code.split("name = \"").nth(1).unwrap().split('"').next().unwrap();
            let lua = json!({ "name": name, "revision": revision });
            if let Some(position) = at(tv, "previous") {
                let old = json!(tv.sources[position].0);
                let row = tv.widgets.iter_mut().find(|row| row["lua"]["revision"] == old).unwrap();
                row["lua"] = lua;
                tv.sources[position] = (revision, command["source"].clone());
            } else {
                assert!(command["previous"].is_null());
                let mut row = row(json!({ "lua": 40 + tv.writes }), [4, 3, 2, 1], true);
                row["lua"] = lua;
                tv.widgets.push(row);
                tv.sources.push((revision, command["source"].clone()));
            }
            ok(json!({ "widgets": tv.widgets }))
        }
        "delete" => {
            tv.writes += 1;
            let position = at(tv, "revision").unwrap();
            tv.sources.remove(position);
            tv.widgets.retain(|row| row["lua"]["revision"] != command["revision"]);
            ok(json!({ "widgets": tv.widgets }))
        }
        _ => refused("Reload the page."),
    }
}

fn row(widget: Value, [column, row, width, height]: [u8; 4], present: bool) -> Value {
    json!({
        "widget": widget, "lua": null, "number": 1, "present": present,
        "column": column, "row": row, "width": width, "height": height, "weather": null, "market": null,
    })
}

fn home() -> Vec<Value> {
    let mut weather = row(json!("weather"), [0, 1, 2, 1], true);
    weather["weather"] = json!({
        "unit": "celsius", "style": "one_line", "small": false, "show_location": true,
        "show_icon": true, "icons": "kuankuan", "location": { "name": "lugar-privado" },
    });
    vec![
        row(json!("greeting"), [0, 0, 4, 1], true),
        weather,
        row(json!({ "extra_weather": 0 }), [0, 0, 2, 2], false),
    ]
}

fn photo(n: usize) -> String {
    format!("custom-{n:032x}")
}

struct Lab {
    tv: Shared,
    secrets: Arc<MemoryStore>,
    service: Service,
    directory: tempfile::TempDir,
    port: u16,
}

impl Lab {
    async fn new() -> Self {
        let tv = Arc::new(Mutex::new(Tv {
            version: "3.26.0",
            settings: json!({
                "wallpaper_cycle": true, "wallpaper_interval_minutes": 60, "campo_futuro": [1, 2],
                "background": photo(1), "greeting_name": "",
            }),
            writes: 0,
            ignore_writes: false,
            refuse_writes: false,
            photos: vec![photo(1), photo(2)],
            widgets: home(),
            late: None,
            sources: vec![],
            lose_reply: false,
        }));
        let port = serve(tv.clone()).await;
        let secrets = Arc::new(MemoryStore::default());
        let directory = tempfile::tempdir().unwrap();
        let service = open(&directory, &secrets, port);
        Self { tv, secrets, service, directory, port }
    }

    async fn paired() -> Self {
        let lab = Self::new().await;
        lab.service.pair("127.0.0.1", "123 456").await.unwrap();
        lab
    }

    /// Um PNG metade preto e a cópia local das duas fotos que já estavam na TV.
    fn pictures(&self) -> std::path::PathBuf {
        let folder = self.directory.path().join("data/originals");
        std::fs::create_dir_all(&folder).unwrap();
        for n in [1, 2] {
            image::RgbImage::new(32, 18).save(folder.join(format!("{}.jpg", photo(n)))).unwrap();
        }
        let path = self.directory.path().join("foto.png");
        let color = |x| if x < 160 { image::Rgb([0, 0, 0]) } else { image::Rgb([200, 90, 10]) };
        image::RgbImage::from_fn(320, 180, |x, _| color(x)).save(&path).unwrap();
        path
    }

    fn photos(&self) -> Vec<String> {
        self.tv.lock().unwrap().photos.clone()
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
    let ports = Ports { luma: port, glasshouse: port, tvmaze: format!("http://127.0.0.1:{port}") };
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
    let entry = lab.service.history()[0].clone();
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

const WHOLE: Crop = Crop { x: 0., y: 0., width: 1. };

#[tokio::test]
async fn adiciona_fundo_e_desfaz() {
    let lab = Lab::paired().await;
    let picture = lab.pictures();
    assert_eq!(lab.service.measure(&picture, WHOLE).await.unwrap().black, 50);
    lab.service.add_background(&picture, WHOLE, false).await.unwrap();
    let gallery = lab.service.gallery().await.unwrap();
    assert_eq!((gallery.items.len(), gallery.photos, gallery.missing_copies), (4, 3, 0));
    assert!(!gallery.items[0].removable && gallery.items[1].current);
    assert_eq!(gallery.items[1].black, Some(100));
    assert!(matches!(gallery.items[3].black, Some(49..=50)));
    lab.service.undo(lab.service.history()[0].id, false, false).await.unwrap();
    assert_eq!(lab.photos(), [photo(1), photo(2)]);
}

#[tokio::test]
async fn remove_o_fundo_em_uso_e_devolve() {
    let lab = Lab::paired().await;
    lab.pictures();
    lab.service.remove_backgrounds(vec![photo(1)], false).await.unwrap();
    assert_eq!(lab.photos(), [photo(2)]);
    assert_eq!(lab.tv.lock().unwrap().settings["background"], photo(2));
    assert_eq!(lab.tv.lock().unwrap().settings["campo_futuro"], json!([1, 2]));
    let id = lab.service.history()[0].id;
    lab.service.undo(id, false, false).await.unwrap();
    assert_eq!(lab.photos().len(), 2);
    lab.service.undo(id, false, false).await.unwrap();
    assert_eq!(lab.photos().len(), 2, "desfazer de novo não duplica");
}

#[tokio::test]
async fn nao_remove_sem_copia_nem_fundo_do_luma() {
    let lab = Lab::paired().await;
    // Não há SSH em 127.0.0.1 com esse caminho: a cópia falha.
    assert!(matches!(lab.service.remove_backgrounds(vec![photo(2)], false).await, Err(Error::Backup)));
    assert!(matches!(lab.service.remove_backgrounds(vec!["midnight".into()], false).await, Err(Error::Invalid(_))));
    assert!(lab.service.remove_backgrounds(vec!["custom-../../x".into()], false).await.is_err());
    assert_eq!((lab.photos().len(), lab.tv.lock().unwrap().writes), (2, 0));
    assert!(lab.service.history().is_empty());
}

#[tokio::test]
async fn envio_sem_resposta_ainda_da_para_desfazer() {
    let lab = Lab::paired().await;
    let picture = lab.pictures();
    lab.tv.lock().unwrap().lose_reply = true;
    assert!(lab.service.add_background(&picture, WHOLE, false).await.is_err());
    let entry = lab.service.history()[0].clone();
    assert_eq!((entry.state, lab.photos().len()), (State::Pending, 3));
    let added = lab.photos()[2].clone();
    let copy = lab.directory.path().join(format!("data/originals/{added}.jpg"));
    image::RgbImage::new(32, 18).save(copy).unwrap();
    lab.service.undo(entry.id, false, false).await.unwrap();
    assert_eq!(lab.photos(), [photo(1), photo(2)]);
}

#[tokio::test]
async fn remove_todos_e_um_desfazer_devolve_todos() {
    let lab = Lab::paired().await;
    lab.pictures();
    lab.service.remove_backgrounds(vec![photo(1), photo(2)], false).await.unwrap();
    assert!(lab.photos().is_empty());
    assert_eq!(lab.tv.lock().unwrap().settings["background"], "midnight");
    assert_eq!(lab.service.history().len(), 1);
    lab.service.undo(lab.service.history()[0].id, false, false).await.unwrap();
    assert_eq!(lab.photos().len(), 2);
}

#[tokio::test]
async fn muda_o_nome_da_saudacao_e_desfaz() {
    let lab = Lab::paired().await;
    lab.service.set_greeting("  João ", false).await.unwrap();
    assert_eq!(lab.service.status().await.unwrap().greeting.as_deref(), Some("João"));
    assert!(lab.service.set_greeting(&"x".repeat(25), false).await.is_err());
    lab.service.undo(lab.service.history()[0].id, false, false).await.unwrap();
    assert_eq!(lab.tv.lock().unwrap().settings["greeting_name"], "");
}

#[tokio::test]
async fn luma_fechado_nao_e_tv_desligada() {
    let lab = Lab::paired().await;
    lab.service.set_glasshouse_token(TOKEN).await.unwrap();
    let path = lab.directory.path();
    let ports = Ports { luma: 9, glasshouse: lab.port, tvmaze: String::new() };
    let closed = Service::new(path.join("config"), path.join("data"), lab.secrets.clone(), ports);
    let status = closed.status().await.unwrap();
    assert_eq!(status.link, Link::LumaClosed);
    assert!(matches!(status.glasshouse, Some(Glasshouse::Ready { .. })));
}

fn place(lab: &Lab, position: usize) -> (bool, u64, u64) {
    let tv = lab.tv.lock().unwrap();
    let row = &tv.widgets[position];
    (row["present"] == true, row["column"].as_u64().unwrap(), row["row"].as_u64().unwrap())
}

#[tokio::test]
async fn move_liga_desliga_e_desfaz_widgets() {
    let lab = Lab::paired().await;
    let undo = || async { lab.service.undo(lab.service.history()[0].id, false, false).await };
    lab.service.arrange_widget(json!("weather"), Target::At { column: 4, row: 3 }, false).await.unwrap();
    assert_eq!(place(&lab, 1), (true, 4, 3));
    undo().await.unwrap();
    assert_eq!(place(&lab, 1), (true, 0, 1));
    lab.service.arrange_widget(json!("greeting"), Target::Hidden, false).await.unwrap();
    undo().await.unwrap();
    assert_eq!(place(&lab, 0), (true, 0, 0));
    // O lugar guardado está ocupado: vai para o primeiro livre.
    lab.service.arrange_widget(json!({ "extra_weather": 0 }), Target::Anywhere, false).await.unwrap();
    assert_eq!(place(&lab, 2), (true, 4, 0));
    undo().await.unwrap();
    assert!(!place(&lab, 2).0);
}

#[tokio::test]
async fn widget_que_nao_cabe_nem_chega_a_tv() {
    let lab = Lab::paired().await;
    for (column, row) in [(3, 0), (5, 3), (255, 255)] {
        let result = lab.service.arrange_widget(json!("weather"), Target::At { column, row }, false).await;
        assert!(matches!(result, Err(Error::Invalid(_))), "{column},{row}");
    }
    assert_eq!(lab.tv.lock().unwrap().writes, 0);
    lab.tv.lock().unwrap().ignore_writes = true;
    let result = lab.service.arrange_widget(json!("greeting"), Target::Hidden, false).await;
    assert!(matches!(result, Err(Error::NotApplied)));
    assert_eq!(lab.service.history()[0].state, State::Pending);
}

#[tokio::test]
async fn muda_a_aparencia_do_clima_sem_guardar_o_local() {
    let lab = Lab::paired().await;
    let widget = lab.service.widgets().await.unwrap()[1].clone();
    let weather = Weather { unit: "fahrenheit".into(), ..widget.weather.unwrap() };
    lab.service.set_weather(widget.id, weather, false).await.unwrap();
    assert_eq!(lab.tv.lock().unwrap().widgets[1]["weather"]["unit"], "fahrenheit");
    lab.service.undo(lab.service.history()[0].id, false, false).await.unwrap();
    assert_eq!(lab.tv.lock().unwrap().widgets[1]["weather"]["unit"], "celsius");
    for file in lab.files() {
        assert!(!std::fs::read_to_string(file).unwrap().contains("lugar-privado"));
    }
}

fn date(name: &str) -> DateItem {
    DateItem { name: name.into(), date: "2030-02-05".into(), yearly: false }
}

#[tokio::test]
async fn cria_edita_e_desfaz_as_datas() {
    let lab = Lab::paired().await;
    assert_eq!(lab.service.dates().await.unwrap().revision, None);
    lab.service.save_dates(vec![date("Viagem")], None, false, false).await.unwrap();
    let first = lab.service.dates().await.unwrap();
    assert!(first.shown && !first.foreign && first.items == [date("Viagem")]);
    lab.service.save_dates(vec![date("Viagem"), date("Show")], first.revision.clone(), false, false).await.unwrap();
    let stale = lab.service.save_dates(vec![], first.revision, false, false).await;
    assert!(matches!(stale, Err(Error::Conflict)));
    lab.service.undo(lab.service.history()[0].id, false, false).await.unwrap();
    assert_eq!(lab.service.dates().await.unwrap().items, [date("Viagem")]);
    // O registro mais antigo é a criação: desfazer apaga o widget.
    let oldest = lab.service.history()[1].id;
    lab.service.undo(oldest, false, false).await.unwrap();
    assert!(lab.tv.lock().unwrap().sources.is_empty());
}

#[tokio::test]
async fn substitui_e_devolve_o_widget_feito_fora_do_app() {
    let lab = Lab::paired().await;
    let old = json!({ "code": "return { name = \"Próximas datas\" }", "url": "", "lan": false, "settings": "{}" });
    {
        let mut tv = lab.tv.lock().unwrap();
        let mut row = row(json!({ "lua": 0 }), [0, 2, 2, 1], true);
        row["lua"] = json!({ "name": "Próximas datas", "revision": "antiga00" });
        tv.widgets.push(row);
        tv.sources.push(("antiga00".into(), old.clone()));
    }
    let content = lab.service.dates().await.unwrap();
    assert!(content.foreign && content.items.is_empty());
    lab.service.save_dates(vec![date("Viagem")], content.revision, false, false).await.unwrap();
    assert_eq!(lab.tv.lock().unwrap().sources.len(), 1);
    lab.service.undo(lab.service.history()[0].id, false, false).await.unwrap();
    assert_eq!(lab.tv.lock().unwrap().sources[0].1, old);
    lab.tv.lock().unwrap().sources[0].1["url"] = "http://10.0.0.9/?k=segredo".into();
    let revision = lab.service.dates().await.unwrap().revision;
    let result = lab.service.save_dates(vec![], revision, false, false).await;
    assert!(matches!(result, Err(Error::Invalid(_))));
}

#[tokio::test]
async fn series_sao_testadas_com_dados_reais_antes_de_salvar() {
    let lab = Lab::paired().await;
    let found = lab.service.search_shows("silo").await.unwrap();
    assert_eq!((found[0].id, found[0].name.as_str()), (5, "Silo"));
    assert_eq!(lab.service.next_episode(5).await.unwrap().date.as_deref(), Some("2030-01-02"));
    let show = |name: &str| Show { id: 5, name: name.into() };
    let refused = lab.service.save_shows(vec![show("recusar")], None, false, false).await;
    assert!(matches!(refused, Err(Error::Refused(_))));
    assert_eq!(lab.tv.lock().unwrap().writes, 0);
    assert!(lab.service.history().is_empty());
    lab.service.save_shows(vec![show("Silo")], None, false, false).await.unwrap();
    assert_eq!(lab.service.shows().await.unwrap().items, [show("Silo")]);
    let url = lab.tv.lock().unwrap().sources[0].1["feeds"]["show5"]["url"].clone();
    assert_eq!(url, "https://api.tvmaze.com/shows/5?embed=nextepisode");
}
