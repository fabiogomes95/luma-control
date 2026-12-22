//! Procura o Luma na mesma faixa /24 do último endereço conhecido.
use super::luma::LumaClient;
use std::{
    net::{Ipv4Addr, SocketAddr},
    sync::Arc,
    time::Duration,
};
use tokio::{net::TcpStream, sync::Semaphore, task::JoinSet, time::timeout};

const PARALLEL: usize = 48;
const CONNECT: Duration = Duration::from_millis(600);

pub async fn find(near: Ipv4Addr, port: u16) -> Vec<Ipv4Addr> {
    let [a, b, c, _] = near.octets();
    let limit = Arc::new(Semaphore::new(PARALLEL));
    let mut tasks = JoinSet::new();
    for last in 1..=254 {
        let (host, limit) = (Ipv4Addr::new(a, b, c, last), limit.clone());
        tasks.spawn(async move {
            let _turn = limit.acquire().await.ok()?;
            let address = SocketAddr::from((host, port));
            timeout(CONNECT, TcpStream::connect(address)).await.ok()?.ok()?;
            LumaClient::new(address).ok()?.is_luma().await.then_some(host)
        });
    }
    let mut found: Vec<_> =
        tasks.join_all().await.into_iter().flatten().collect();
    found.sort_unstable();
    found
}
