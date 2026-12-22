//! Usa o `ssh` do sistema, que já conhece as chaves e os hosts do usuário.
use serde::Serialize;
use std::{net::Ipv4Addr, process::Stdio, time::Duration};
use tokio::{process::Command, time::timeout};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SshState {
    Ready,
    Unavailable,
}

/// Só testa o acesso; não executa nada além de `true`.
pub async fn check(host: Ipv4Addr) -> SshState {
    let child = Command::new("ssh")
        .args(["-o", "BatchMode=yes", "-o", "ConnectTimeout=4", "-o", "LogLevel=ERROR"])
        .arg(format!("root@{host}"))
        .arg("true")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .status();
    match timeout(Duration::from_secs(6), child).await {
        Ok(Ok(status)) if status.success() => SshState::Ready,
        _ => SshState::Unavailable,
    }
}
