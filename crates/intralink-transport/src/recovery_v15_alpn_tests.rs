//! Mixed-version rejection using only fresh loopback endpoints.
use anyhow::{Context, Result, ensure};
use iroh::{EndpointAddr, SecretKey};
use std::time::Duration;
use tokio::time::timeout;

const LAB_ALPN: &[u8] = b"intralink/test/recovery-v15/1";

#[tokio::test]
async fn mixed_v14_v15_alpn_never_opens_a_session() -> Result<()> {
    let v14 = crate::desktop::PARALLEL_VIEW_ALPN;
    for (listen, request) in [(LAB_ALPN, v14), (v14, LAB_ALPN)] {
        let host =
            crate::bind_for_protocol(SecretKey::generate(), "127.0.0.1:0".parse()?, Some(listen))
                .await?;
        let client =
            crate::bind_for_protocol(SecretKey::generate(), "127.0.0.1:0".parse()?, None).await?;
        let result = async {
            let address = host
                .bound_sockets()
                .into_iter()
                .find(|a| a.is_ipv4() && a.ip().is_loopback())
                .context("Missing loopback endpoint")?;
            let connect =
                client.connect(EndpointAddr::new(host.id()).with_ip_addr(address), request);
            let accept = async {
                if let Ok(Some(incoming)) = timeout(Duration::from_secs(2), host.accept()).await {
                    ensure!(
                        timeout(Duration::from_secs(2), incoming)
                            .await
                            .is_ok_and(|r| r.is_err()),
                        "Unexpected mixed-version incoming connection"
                    );
                }
                Ok::<(), anyhow::Error>(())
            };
            let (outgoing, incoming) =
                tokio::join!(timeout(Duration::from_secs(4), connect), accept);
            ensure!(
                !matches!(outgoing, Ok(Ok(_))),
                "Unexpected mixed-version outgoing connection"
            );
            incoming
        }
        .await;
        timeout(Duration::from_secs(3), client.close()).await?;
        timeout(Duration::from_secs(3), host.close()).await?;
        result?;
    }
    Ok(())
}
