//! Usa o `ssh` do sistema, que já conhece as chaves e os hosts do usuário.
use serde::Serialize;
use std::{net::Ipv4Addr, process::Stdio, time::Duration};
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, process::Command, time::timeout};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SshState {
    Ready,
    Unavailable,
}

/// Só testa o acesso; não executa nada além de `true`.
pub async fn check(host: Ipv4Addr) -> SshState {
    let mut command = command(host);
    let child = command.arg("true").stdout(Stdio::null()).status();
    match timeout(Duration::from_secs(6), child).await {
        Ok(Ok(status)) if status.success() => SshState::Ready,
        _ => SshState::Unavailable,
    }
}

/// Lê um arquivo da TV. O caminho é montado pelo app, nunca digitado.
pub async fn read(host: Ipv4Addr, path: &str, max: usize) -> Option<Vec<u8>> {
    let safe = |b: u8| b.is_ascii_alphanumeric() || b"/._-".contains(&b);
    if !path.bytes().all(safe) {
        return None;
    }
    let work = async {
        let mut child = command(host).arg("cat").arg(path).stdout(Stdio::piped()).spawn().ok()?;
        let mut bytes = Vec::new();
        let limit = u64::try_from(max).ok()?.saturating_add(1);
        child.stdout.take()?.take(limit).read_to_end(&mut bytes).await.ok()?;
        if bytes.len() > max {
            return None;
        }
        child.wait().await.ok()?.success().then_some(bytes)
    };
    timeout(Duration::from_secs(15), work).await.ok().flatten()
}

/// Roda um script fixo do app na TV, pela entrada padrão do `sh`.
pub async fn run(host: Ipv4Addr, script: &str) -> Option<String> {
    let work = async {
        let mut child = command(host)
            .args(["sh", "-s"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .ok()?;
        let mut input = child.stdin.take()?;
        input.write_all(script.as_bytes()).await.ok()?;
        drop(input);
        let output = child.wait_with_output().await.ok()?;
        output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    };
    timeout(Duration::from_secs(45), work).await.ok().flatten()
}

fn command(host: Ipv4Addr) -> Command {
    let mut command = Command::new("ssh");
    command
        .args(["-o", "BatchMode=yes", "-o", "ConnectTimeout=4", "-o", "LogLevel=ERROR"])
        .arg(format!("root@{host}"))
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    command
}
