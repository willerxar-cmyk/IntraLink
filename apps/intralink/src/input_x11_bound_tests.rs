//! Isolated real RandR + XTEST + pinned QUIC fixture. No production route
//! relaxation: loopback is constructed here only for the test binary.
use anyhow::{Context, Result, ensure};
use intralink_core::{display_binding::DisplayBinding, input::Event};
use intralink_input_x11::{NativeInput, observe_primary};
use intralink_transport::{
    bind_workspace_controller,
    input::{Delivery, InputConnection, bind_input_bound, serve_input_bound},
};
use iroh::SecretKey;
use std::{net::SocketAddr, time::Duration};
use tokio::{sync::mpsc, time::timeout};

#[tokio::test]
#[ignore = "requires a dedicated authenticated Xvfb server, never a real user desktop"]
async fn native_xvfb_bound_input_quic() -> Result<()> {
    let display = std::env::var("DISPLAY")?;
    ensure!(
        std::env::var("INTRALINK_X11_TEST_DISPLAY").as_deref() == Ok(display.as_str()),
        "Native test must run on a dedicated Xvfb display"
    );
    let observed = observe_primary()?;
    let mut native = NativeInput::open_bound(observed)?;
    assert!(native.poll()?);
    native.verify_bound()?;
    let binding = DisplayBinding::new(
        *SecretKey::generate().public().as_bytes(),
        observed.monitor,
        observed.display,
    )
    .context("Invalid fixture observation")?;
    let host = bind_input_bound(SecretKey::generate(), "127.0.0.1:0".parse()?).await?;
    let address = host
        .bound_sockets()
        .into_iter()
        .find(SocketAddr::is_ipv4)
        .context("Missing fixture IPv4 socket")?;
    let base = bind_workspace_controller(SecretKey::generate()).await?;
    let approved = base.id();
    let expected = host.id();
    let (sink, mut deliveries) = mpsc::channel::<Delivery>(1);
    let endpoint = host.clone();
    let mut server =
        tokio::spawn(
            async move { serve_input_bound(&endpoint, approved, 15, sink, binding).await },
        );
    let controller = base.clone();
    let mut client = tokio::spawn(async move {
        let mut connection =
            InputConnection::connect_bound(&controller, expected, &[address]).await?;
        assert_eq!(connection.binding(), Some(binding));
        assert_eq!(connection.display(), Some(observed.display));
        assert!(!connection.active());
        for event in [
            Event::Activate,
            Event::Move { x: 65535, y: 65535 },
            Event::Deactivate,
            Event::End,
        ] {
            connection.send(event).await?;
        }
        Ok::<(), anyhow::Error>(())
    });
    let outcome = timeout(Duration::from_secs(20), async {
        let mut events = Vec::new();
        while let Some(delivery) = deliveries.recv().await {
            ensure!(native.poll()?, "Fixture indicator stopped");
            let event = delivery.record.event;
            let applied = native.apply(delivery.record);
            let ok = applied.is_ok();
            ensure!(
                delivery.accepted.send(applied).is_ok() && ok,
                "Native acceptance failed"
            );
            events.push(event);
        }
        assert_eq!(
            events,
            [
                Event::Activate,
                Event::Move { x: 65535, y: 65535 },
                Event::Deactivate,
                Event::End
            ]
        );
        (&mut client).await??;
        assert_eq!((&mut server).await??, 4);
        Ok::<(), anyhow::Error>(())
    })
    .await;
    if !client.is_finished() {
        client.abort();
    }
    if !server.is_finished() {
        server.abort();
    }
    drop(deliveries);
    native.release_all()?;
    host.close().await;
    base.close().await;
    outcome??;
    println!(
        "NATIVE_X11_BOUND_QUIC_PASS real RandR binding echoed; accepted XTEST move and release in disposable Xvfb only"
    );
    Ok(())
}
