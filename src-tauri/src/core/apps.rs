//! Apps abertos na TV e o fechamento deles, para liberar RAM. Uso esporádico, sempre confirmado.
use super::{Error, Result, ssh};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, net::Ipv4Addr};

/// Mantêm o botão Home e o acesso à TV.
const ESSENTIAL: [&str; 4] = [
    "com.ecklf.luma",
    "org.webosbrew.homechooser",
    "org.webosbrew.hbchannel",
    "org.webosbrew.safeupdate",
];

/// A luna-send às vezes volta vazia, por isso repete a leitura. `T`: apps instalados pelo usuário.
const READ: &str = r#"
ask() { i=0; while [ $i -lt 4 ]; do o=$(luna-send -n 1 -w 3000 "luna://com.webos.applicationManager/$1" '{}' < /dev/null 2>/dev/null); [ -n "$o" ] && break; i=$((i+1)); done; echo "$2 $o" | tr '\n' ' '; echo; }
ask running R
ask getForegroundAppInfo F
awk '/^MemAvailable:/ { print "M " int($2 / 1024) }' /proc/meminfo
for f in /media/developer/apps/usr/palm/applications/*/appinfo.json /media/cryptofs/apps/usr/palm/applications/*/appinfo.json; do
  [ -f "$f" ] || continue
  d=${f%/appinfo.json}
  echo "T ${d##*/} $(sed -n 's/.*"title"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$f" | head -n 1)"
done
"#;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OpenApp {
    pub id: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Closable {
    pub apps: Vec<OpenApp>,
    pub available_mb: u64,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Freed {
    pub closed: usize,
    /// Pedidos que a TV não atendeu.
    pub remaining: usize,
    pub before_mb: u64,
    pub after_mb: u64,
}

pub async fn closable(host: Ipv4Addr) -> Result<Closable> {
    parse(&ssh::run(host, READ).await.ok_or(Error::Ssh)?)
}

/// Só fecha o que ainda está na lista permitida no momento do fechamento.
pub async fn close(host: Ipv4Addr, ids: &[String]) -> Result<Freed> {
    let before = closable(host).await?;
    let chosen: Vec<&str> =
        before.apps.iter().filter(|app| ids.contains(&app.id)).map(|app| app.id.as_str()).collect();
    if chosen.is_empty() {
        let mb = before.available_mb;
        return Ok(Freed { closed: 0, remaining: 0, before_mb: mb, after_mb: mb });
    }
    let mut script = String::new();
    for id in &chosen {
        script.push_str(&format!(
            "luna-send -n 1 -w 3000 luna://com.webos.applicationManager/closeByAppId '{{\"id\":\"{id}\"}}' < /dev/null > /dev/null 2>&1\n"
        ));
    }
    script.push_str("sleep 3\n");
    ssh::run(host, &script).await.ok_or(Error::Ssh)?;
    let after = closable(host).await?;
    let remaining =
        after.apps.iter().filter(|app| chosen.contains(&app.id.as_str())).count();
    Ok(Freed {
        closed: chosen.len() - remaining,
        remaining,
        before_mb: before.available_mb,
        after_mb: after.available_mb,
    })
}

fn parse(text: &str) -> Result<Closable> {
    #[derive(Deserialize)]
    struct Running {
        running: Vec<Item>,
    }
    #[derive(Deserialize)]
    struct Item {
        id: String,
    }
    #[derive(Deserialize)]
    struct Foreground {
        #[serde(rename = "appId", default)]
        app: String,
        #[serde(rename = "returnValue", default = "answered")]
        answered: bool,
    }
    fn answered() -> bool {
        true
    }
    let line = |tag: &str| text.lines().find_map(|line| line.strip_prefix(tag));
    let running: Running =
        serde_json::from_str(line("R ").ok_or(Error::Format)?).map_err(|_| Error::Format)?;
    // Sem saber o que está na tela, não oferece fechar nada.
    let foreground: Foreground =
        serde_json::from_str(line("F ").ok_or(Error::Format)?).map_err(|_| Error::Format)?;
    if !foreground.answered {
        return Err(Error::Format);
    }
    let available_mb = line("M ").and_then(|v| v.trim().parse().ok()).ok_or(Error::Format)?;
    let installed: HashMap<&str, &str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("T "))
        .map(|line| line.split_once(' ').unwrap_or((line, "")))
        .collect();
    let safe = |id: &str| id.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    let mut apps: Vec<OpenApp> = running
        .running
        .into_iter()
        .map(|item| item.id)
        .filter(|id| safe(id) && !ESSENTIAL.contains(&id.as_str()) && *id != foreground.app)
        .filter_map(|id| {
            let title = installed.get(id.as_str())?.trim();
            let title = if title.is_empty() { id.clone() } else { title.to_owned() };
            Some(OpenApp { id, title })
        })
        .collect();
    apps.sort_by(|a, b| a.id.cmp(&b.id));
    apps.dedup();
    Ok(Closable { apps, available_mb })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TV: &str = "R {\"running\":[{\"id\":\"com.webos.app.hdmi4\"},{\"id\":\"com.ecklf.luma\"},{\"id\":\"amazon\"},{\"id\":\"filme.app\"},{\"id\":\"mau'; reboot\"}]}\n\
        F {\"appId\":\"filme.app\",\"returnValue\":true}\nM 612\n\
        T com.ecklf.luma Luma\nT amazon Prime Video\nT filme.app Filme\nT mau'; reboot x\n";

    #[test]
    fn so_oferece_app_do_usuario_fora_da_tela() {
        let found = parse(TV).unwrap();
        let amazon = OpenApp { id: "amazon".into(), title: "Prime Video".into() };
        assert_eq!(found, Closable { apps: vec![amazon], available_mb: 612 });
    }

    #[test]
    fn sem_resposta_da_tv_nao_oferece_nada() {
        assert!(parse(&TV.replace("F {\"appId\":\"filme.app\",\"returnValue\":true}", "F ")).is_err());
        assert!(parse(&TV.replace("\"appId\":\"filme.app\",\"returnValue\":true", "\"returnValue\":false")).is_err());
        assert!(parse("R \nF \nM 612\n").is_err());
    }
}
