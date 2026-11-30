//! Independent terminal controls after the entire observed-stop record window.
use super::*;

const RAW_LAST: u32 = 1200;

#[derive(Clone, Copy, Debug)]
pub(super) enum TerminalFault {
    WrongLast,
    PartialControl,
    TrailingByte,
    MissingFin,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum TerminalAttack {
    Feedback(TerminalFault),
    Data(TerminalFault),
}

async fn raw_fin(rx: &mut RecvStream) -> Result<()> {
    let mut b = [0; 1];
    ensure!(rx.read(&mut b).await?.is_none(), "Independent expected FIN");
    Ok(())
}

async fn transfer(p: &mut RawPeer, sending: bool) -> Result<()> {
    // Independent four-record schedule; the first record is primary-only.
    let mut next = 1;
    for oldest in 1..=RAW_LAST {
        let limit = if oldest == 1 { 1 } else { 4 };
        while next <= RAW_LAST && next < oldest + limit {
            if sending {
                p.write_primary(next).await?;
            } else {
                p.read_primary(next).await?;
            }
            if next > 1 {
                // Pairs are odd then even on the secondary, except the
                // final even record, which is independently scheduled.
                let pair = if next == RAW_LAST {
                    [Some((next, 0)), None]
                } else if next % 2 == 1 {
                    [Some((next, 1)), Some((next - 1, 0))]
                } else {
                    [None, None]
                };
                for (seq, index) in pair.into_iter().flatten() {
                    if sending {
                        write_data(&mut p.secondary_tx, p.session, seq, index).await?;
                    } else {
                        read_data(&mut p.secondary_rx, p.session, seq, index).await?;
                    }
                }
            }
            next += 1;
        }
        if sending {
            read_eq(&mut p.rx, control(p.session, 3, oldest, 0)).await?;
        } else {
            p.receipt(oldest).await?;
        }
    }
    if sending {
        p.secondary_tx.finish()?;
    } else {
        raw_fin(&mut p.secondary_rx).await?;
    }
    Ok(())
}

async fn malformed_terminal(p: &mut RawPeer, tag: u8, fault: TerminalFault) -> Result<()> {
    let last = if matches!(fault, TerminalFault::WrongLast) {
        RAW_LAST - 1
    } else {
        RAW_LAST
    };
    let envelope = control(p.session, tag, last, 0);
    if matches!(fault, TerminalFault::PartialControl) {
        p.tx.write_all(&envelope[..17]).await?;
    } else {
        p.tx.write_all(&envelope).await?;
    }
    if matches!(fault, TerminalFault::TrailingByte) {
        p.tx.write_all(&[0x5a]).await?;
    }
    if !matches!(fault, TerminalFault::MissingFin) {
        p.tx.finish()?;
    }
    Ok(())
}

pub(super) async fn hostile_terminal(
    conn: &Connection,
    local: EndpointId,
    remote: EndpointId,
    attack: TerminalAttack,
) -> Result<()> {
    match attack {
        TerminalAttack::Feedback(fault) => {
            let mut p = negotiate_raw(conn, local, remote, false).await?;
            transfer(&mut p, false).await?;
            read_eq(&mut p.rx, control(p.session, 6, RAW_LAST, 0)).await?;
            raw_fin(&mut p.rx).await?;
            malformed_terminal(&mut p, 7, fault).await?;
            // No peer drop can synthesize a FIN or shorten a silent fault.
            conn.closed().await;
        }
        TerminalAttack::Data(fault) => {
            let mut p = negotiate_raw(conn, local, remote, true).await?;
            transfer(&mut p, true).await?;
            malformed_terminal(&mut p, 6, fault).await?;
            // Invalid End/FIN must not cause even one byte of EndReceipt.
            let mut b = [0; 1];
            ensure!(
                !matches!(p.rx.read(&mut b).await, Ok(Some(_))),
                "Invalid terminal input produced feedback"
            );
            conn.closed().await;
        }
    }
    Ok(())
}

async fn check_terminal(attack: TerminalAttack) -> Result<()> {
    let (error, p) = run(Attack::Terminal(attack)).await?;
    let message = format!("{error:#}");
    assert_eq!(p.credit.receipts, RAW_LAST as usize);
    assert_eq!(p.credit.peak, 4);
    assert_eq!(p.retired_at, None);
    assert_eq!(p.repaired, 0);
    assert_eq!(p.repair_bytes, 0);
    let fault = match attack {
        TerminalAttack::Feedback(f) | TerminalAttack::Data(f) => f,
    };
    match fault {
        TerminalFault::WrongLast => assert!(
            message.contains(match attack {
                TerminalAttack::Feedback(_) => "Wrong async terminal receipt",
                TerminalAttack::Data(_) => "Wrong async End",
            }),
            "{message}"
        ),
        TerminalFault::PartialControl => assert!(
            message.contains("early")
                || message.contains("finished")
                || message.contains("end of stream"),
            "{message}"
        ),
        TerminalFault::TrailingByte => {
            assert!(message.contains("Trailing byte before FIN"), "{message}")
        }
        TerminalFault::MissingFin => assert!(
            message.contains("deadline") || message.contains("elapsed"),
            "{message}"
        ),
    }
    println!(
        "ASYNC_RAW_TERMINAL_REJECT {attack:?} receipts={} repairs={} reason={message}",
        p.credit.receipts, p.repaired
    );
    Ok(())
}

#[tokio::test]
async fn async_striped_independent_terminal_feedback_rejected() -> Result<()> {
    for fault in [
        TerminalFault::WrongLast,
        TerminalFault::PartialControl,
        TerminalFault::TrailingByte,
        TerminalFault::MissingFin,
    ] {
        check_terminal(TerminalAttack::Feedback(fault)).await?;
    }
    Ok(())
}

#[tokio::test]
async fn async_striped_independent_terminal_data_rejected() -> Result<()> {
    for fault in [
        TerminalFault::WrongLast,
        TerminalFault::PartialControl,
        TerminalFault::TrailingByte,
        TerminalFault::MissingFin,
    ] {
        check_terminal(TerminalAttack::Data(fault)).await?;
    }
    Ok(())
}
