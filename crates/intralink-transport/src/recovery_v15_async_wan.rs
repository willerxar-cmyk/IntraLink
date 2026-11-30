//! Opt-in generated-only v15 experiment over a pinned direct WAN connection.
//! Never exposes screen/input, production media, discovery, or arbitrary data.
use super::*;
use crate::online::RelayRoute;
use iroh::{Endpoint, EndpointId, SecretKey};
use std::time::Duration;

pub(crate) const ALPN: &[u8] = WAN_RECOVER.alpn;
pub(crate) const OBSERVED_ALPN: &[u8] = OBSERVE_STOP.alpn;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    Clean,
    FinAt(usize),
    ResetAt(usize),
    Observe,
    StopAt(usize),
}

impl std::str::FromStr for Plan {
    type Err = anyhow::Error;
    fn from_str(raw: &str) -> Result<Self> {
        if raw == "observe" {
            return Ok(Self::Observe);
        }
        if raw == "clean" {
            return Ok(Self::Clean);
        }
        let (kind, at) = raw
            .split_once(':')
            .context("Expected clean, fin:ODD or reset:ODD")?;
        let at: usize = at.parse()?;
        ensure!(
            (9..=WAN_RECOVER.records - 5).contains(&at) && !at.is_multiple_of(2),
            "Fault must be at a complete scheduled pair before the last window"
        );
        match kind {
            "fin" => Ok(Self::FinAt(at)),
            "reset" => Ok(Self::ResetAt(at)),
            "stop" => Ok(Self::StopAt(at)),
            _ => anyhow::bail!("Unknown generated fault"),
        }
    }
}

impl Plan {
    fn fault(self) -> Fault {
        match self {
            Self::Clean | Self::Observe | Self::StopAt(_) => Fault::None,
            Self::FinAt(at) => Fault::FinAt(at),
            Self::ResetAt(at) => Fault::ResetAt(at),
        }
    }
    fn at(self) -> Option<usize> {
        match self {
            Self::Clean | Self::Observe => None,
            Self::FinAt(at) | Self::ResetAt(at) | Self::StopAt(at) => Some(at),
        }
    }
    fn profile(self) -> SessionProfile {
        match self {
            Self::Observe | Self::StopAt(_) => OBSERVE_STOP,
            _ => WAN_RECOVER,
        }
    }
    fn receiver_action(self) -> ReceiverAction {
        match self {
            Self::StopAt(at) => ReceiverAction::StopAt(at),
            _ => ReceiverAction::None,
        }
    }
    fn validate_role(self, send: bool) -> Result<()> {
        self.validate()?;
        ensure!(
            !matches!(self, Self::Observe) || send,
            "observe is sender-only"
        );
        ensure!(
            !matches!(self, Self::StopAt(_)) || !send,
            "stop is receiver-only"
        );
        Ok(())
    }
    fn validate(self) -> Result<()> {
        if let Some(at) = self.at() {
            ensure!(
                (9..=WAN_RECOVER.records - 5).contains(&at) && !at.is_multiple_of(2),
                "Invalid fault position"
            );
        }
        Ok(())
    }
}

pub async fn bind(
    route: &RelayRoute,
    secret: SecretKey,
    receive: bool,
    plan: Plan,
) -> Result<Endpoint> {
    plan.validate_role(!receive)?;
    route
        .bind_native_v15_fixture(secret, receive, plan.profile().id == OBSERVE_STOP.id)
        .await
}

fn verify(proof: &Proof, plan: Plan, send: bool) -> Result<()> {
    ensure!(
        proof.credit.complete
            && proof.credit.receipts == WAN_RECOVER.records
            && proof.credit.refills_while_outstanding == WAN_RECOVER.records - INITIAL_LAST
            && proof.credit.peak == WINDOW
            && proof.credit.peak_bytes == WINDOW * LENGTH
            && proof.joined
            && proof.authority_released
            && proof.copies_released
            && (F..=COPY_LIMIT).contains(&proof.copy_peak),
        "Incomplete WAN v15 proof"
    );
    if matches!(plan, Plan::Observe | Plan::StopAt(_)) {
        let retired = proof.retired_at.context("Missing observed retirement")?;
        ensure!(
            (8..=WAN_RECOVER.records - 6).contains(&retired) && retired.is_multiple_of(2),
            "Invalid observed retirement boundary"
        );
        if let Plan::StopAt(at) = plan {
            ensure!(retired == at - 1, "Wrong receiver stop boundary");
        }
        ensure!(
            proof.peer_stop_observed == send
                && proof.receiver_action_reached != send
                && !proof.injected
                && proof.retired_before == retired + WINDOW
                && proof.repaired == WINDOW
                && proof.repair_bytes == 2 * LENGTH
                && proof.primary_refills_after_retirement
                    == WAN_RECOVER.records - (retired + WINDOW) + 1,
            "Incomplete independent STOP proof"
        );
    } else if let Some(at) = plan.at() {
        let retired = at - 1;
        ensure!(
            proof.retired_at == Some(retired)
                && proof.retired_before == retired + WINDOW
                && proof.repaired == WINDOW
                && proof.repair_bytes == 2 * LENGTH
                && proof.primary_refills_after_retirement
                    == WAN_RECOVER.records - (retired + WINDOW) + 1
                && proof.injected == send,
            "Unexpected WAN retirement evidence"
        );
    } else {
        ensure!(
            proof.retired_at.is_none()
                && proof.repaired == 0
                && !proof.injected
                && proof.jobs == WAN_RECOVER.records - 1,
            "Unexpected clean-path fault"
        );
    }
    Ok(())
}

/// One authorized peer, one generated session, no alternate route or retry.
pub async fn run(
    endpoint: &Endpoint,
    route: &RelayRoute,
    peer: EndpointId,
    send: bool,
    plan: Plan,
) -> Result<()> {
    plan.validate_role(send)?;
    let profile = plan.profile();
    ensure!(
        route.is_native() && endpoint.id() != peer,
        "Explicit direct route and distinct pin required"
    );
    let started = Instant::now();
    let connect_deadline = started + Duration::from_secs(30);
    let conn = timeout_at(connect_deadline, async {
        if send {
            Ok::<_, anyhow::Error>(endpoint.connect(route.target(peer), profile.alpn).await?)
        } else {
            Ok(endpoint.accept().await.context("Missing v15 peer")?.await?)
        }
    })
    .await
    .context("WAN v15 connection deadline")??;
    let result = async {
        ensure!(conn.remote_id() == peer && conn.alpn() == profile.alpn, "Unexpected WAN v15 peer or ALPN");
        let connected = started.elapsed();
        let admission = crate::native_peer::admit(&conn).await?;
        let direct = started.elapsed();
        let session_started = Instant::now();
        let peer_context = Peer {
            conn: &conn, local: endpoint.id(), remote: peer,
            deadline: session_started + SESSION, profile,
            admission: Some(&admission),
        };
        let mut proof = Proof::default();
        let result = if send {
            sender(peer_context, plan.fault(), &mut proof).await
        } else {
            receiver(peer_context, plan.receiver_action(), &mut proof).await
        };
        println!("V15_WAN_EVIDENCE send={send} plan={plan:?} connected_ms={} direct_ms={} session_ms={} proof={proof:?}", connected.as_millis(), direct.as_millis(), session_started.elapsed().as_millis());
        result?;
        verify(&proof, plan, send)?;
        println!("V15_WAN_PASS send={send} plan={plan:?} records={} payload_bytes={} repair_bytes={} copy_peak={} joined=true",
            proof.credit.receipts, proof.credit.receipts * LENGTH, proof.repair_bytes, proof.copy_peak);
        Ok::<_, anyhow::Error>(())
    }.await;
    if result.is_err() {
        conn.close(1u32.into(), b"generated WAN v15 abort");
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wan_v15_plan_rejects_bad_fault_positions_and_unrecognized_modes() {
        for text in [
            "fin:0",
            "reset:10",
            "fin:1197",
            "reset:1201",
            "relay",
            "fin:-1",
        ] {
            assert!(text.parse::<Plan>().is_err(), "{text}");
        }
        assert_eq!("clean".parse::<Plan>().unwrap(), Plan::Clean);
        assert_eq!("fin:601".parse::<Plan>().unwrap(), Plan::FinAt(601));
        assert!(Plan::ResetAt(2).validate().is_err());
        assert_eq!("stop:101".parse::<Plan>().unwrap(), Plan::StopAt(101));
        assert!(Plan::Observe.validate_role(false).is_err());
        assert!(Plan::StopAt(101).validate_role(true).is_err());
        assert_ne!(Plan::Observe.profile().alpn, Plan::Clean.profile().alpn);
    }
}
