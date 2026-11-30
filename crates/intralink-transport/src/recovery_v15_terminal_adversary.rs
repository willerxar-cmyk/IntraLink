//! Independent terminal controls after the entire observed-stop record window.
use super::*;

const RAW_LAST: u32 = 1200;
const RETIRE_AT: u32 = 8;
const RETIRE_BEFORE: u32 = 12;

#[derive(Clone, Copy, Debug)]
pub(super) enum TerminalFault {
    WrongLast,
    PartialControl,
    TrailingByte,
    MissingFin,
    SilentControl,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum TerminalAttack {
    Feedback(TerminalFault, bool),
    Data(TerminalFault, bool),
}

async fn raw_fin(rx: &mut RecvStream) -> Result<()> {
    let mut b = [0; 1];
    ensure!(rx.read(&mut b).await?.is_none(), "Independent expected FIN");
    Ok(())
}

async fn primary_only(p: &mut RawPeer, seq: u32, sending: bool) -> Result<()> {
    let envelope = control(p.session, 2, seq, 0);
    if sending {
        p.tx.write_all(&envelope).await?;
        for index in 0..2 {
            write_data(&mut p.tx, p.session, seq, index).await?;
        }
    } else {
        read_eq(&mut p.rx, envelope).await?;
        for index in 0..2 {
            read_data(&mut p.rx, p.session, seq, index).await?;
        }
    }
    Ok(())
}

async fn exchange_retirement(p: &mut RawPeer, sending: bool) -> Result<()> {
    let envelope = retirement(p.session, RETIRE_AT);
    if sending {
        ensure!(
            p.secondary_tx.stopped().await? == Some(RAW_STOP.into()),
            "Independent terminal peer did not observe actual STOP"
        );
        read_eq(&mut p.rx, envelope).await?;
        p.tx.write_all(&envelope).await?;
    } else {
        p.tx.write_all(&envelope).await?;
        read_eq(&mut p.rx, envelope).await?;
    }
    Ok(())
}

async fn repair(p: &mut RawPeer, seq: u32, sending: bool) -> Result<()> {
    let index = if seq.is_multiple_of(2) { 0 } else { 1 };
    let envelope = control(p.session, 4, seq, 1 << index);
    if sending {
        read_eq(&mut p.rx, envelope).await?;
        write_data(&mut p.tx, p.session, seq, index).await?;
    } else {
        p.tx.write_all(&envelope).await?;
        read_data(&mut p.rx, p.session, seq, index).await?;
    }
    Ok(())
}

async fn transfer(p: &mut RawPeer, sending: bool, recovered: bool) -> Result<()> {
    // Independent four-record schedule; first record is primary-only.
    let mut next = 1;
    for oldest in 1..=RAW_LAST {
        let limit = if oldest == 1 { 1 } else { 4 };
        while next <= RAW_LAST && next < oldest + limit {
            if recovered && next >= RETIRE_BEFORE {
                primary_only(p, next, sending).await?;
            } else if sending {
                p.write_primary(next).await?;
            } else {
                p.read_primary(next).await?;
            }
            if recovered && next == 9 && !sending {
                p.secondary_rx.stop(RAW_STOP.into())?;
            }
            if next > 1 && (!recovered || next < 9) {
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
        if recovered && oldest == RETIRE_AT {
            ensure!(
                next == RETIRE_BEFORE,
                "Independent retirement credit mismatch"
            );
            exchange_retirement(p, sending).await?;
        }
        if recovered && (RETIRE_AT..RETIRE_BEFORE).contains(&oldest) {
            repair(p, oldest, sending).await?;
        }
        if sending {
            read_eq(&mut p.rx, control(p.session, 3, oldest, 0)).await?;
        } else {
            p.receipt(oldest).await?;
        }
    }
    if !recovered {
        if sending {
            p.secondary_tx.finish()?;
        } else {
            raw_fin(&mut p.secondary_rx).await?;
        }
    }
    Ok(())
}

async fn malformed_terminal(p: &mut RawPeer, tag: u8, fault: TerminalFault) -> Result<()> {
    if matches!(fault, TerminalFault::SilentControl) {
        return Ok(());
    }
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
        TerminalAttack::Feedback(fault, recovered) => {
            let mut p = negotiate_raw(conn, local, remote, false).await?;
            transfer(&mut p, false, recovered).await?;
            read_eq(&mut p.rx, control(p.session, 6, RAW_LAST, 0)).await?;
            raw_fin(&mut p.rx).await?;
            malformed_terminal(&mut p, 7, fault).await?;
            // No peer drop can synthesize a FIN or shorten a silent fault.
            conn.closed().await;
        }
        TerminalAttack::Data(fault, recovered) => {
            let mut p = negotiate_raw(conn, local, remote, true).await?;
            transfer(&mut p, true, recovered).await?;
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
    let (fault, recovered) = match attack {
        TerminalAttack::Feedback(f, r) | TerminalAttack::Data(f, r) => (f, r),
    };
    if recovered {
        assert_eq!(p.retired_at, Some(8));
        assert_eq!(p.retired_before, 12);
        assert_eq!(p.repaired, 4);
        assert_eq!(p.repair_bytes, 65570);
        assert_eq!(p.primary_refills_after_retirement, 1189);
        match attack {
            TerminalAttack::Feedback(..) => assert!(p.peer_stop_observed),
            TerminalAttack::Data(..) => assert!(p.receiver_action_reached),
        }
    } else {
        assert_eq!(p.retired_at, None);
        assert_eq!(p.repaired, 0);
        assert_eq!(p.repair_bytes, 0);
    }
    match fault {
        TerminalFault::WrongLast => assert!(
            message.contains(match attack {
                TerminalAttack::Feedback(..) => "Wrong async terminal receipt",
                TerminalAttack::Data(..) => "Wrong async End",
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
        TerminalFault::MissingFin | TerminalFault::SilentControl => assert!(
            message.contains("deadline") || message.contains("elapsed"),
            "{message}"
        ),
    }
    println!(
        "ASYNC_RAW_TERMINAL_REJECT {attack:?} receipts={} repairs={} repaired_bytes={} refills={} reason={message}",
        p.credit.receipts, p.repaired, p.repair_bytes, p.primary_refills_after_retirement
    );
    Ok(())
}

const FAULTS: [TerminalFault; 5] = [
    TerminalFault::WrongLast,
    TerminalFault::PartialControl,
    TerminalFault::TrailingByte,
    TerminalFault::MissingFin,
    TerminalFault::SilentControl,
];

#[tokio::test]
async fn async_striped_independent_terminal_feedback_rejected() -> Result<()> {
    for fault in FAULTS {
        check_terminal(TerminalAttack::Feedback(fault, false)).await?;
    }
    Ok(())
}

#[tokio::test]
async fn async_striped_independent_terminal_data_rejected() -> Result<()> {
    for fault in FAULTS {
        check_terminal(TerminalAttack::Data(fault, false)).await?;
    }
    Ok(())
}

#[tokio::test]
async fn async_striped_independent_terminal_recovered_feedback_rejected() -> Result<()> {
    for fault in FAULTS {
        check_terminal(TerminalAttack::Feedback(fault, true)).await?;
    }
    Ok(())
}

#[tokio::test]
async fn async_striped_independent_terminal_recovered_data_rejected() -> Result<()> {
    for fault in FAULTS {
        check_terminal(TerminalAttack::Data(fault, true)).await?;
    }
    Ok(())
}
