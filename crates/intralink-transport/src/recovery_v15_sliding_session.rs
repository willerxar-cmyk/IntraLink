//! Test-only session owner: exact local approval, connection-bound negotiation.
use super::*;
use iroh::{EndpointId, endpoint::Side};

const OPEN_BYTES: usize = 208;
pub(super) const BIND_BYTES: usize = 240;

#[derive(Clone, Copy)]
pub(super) struct Pins {
    pub local: EndpointId,
    pub remote: EndpointId,
}

impl Pins {
    fn ordered(self, conn: &Connection, initiator: bool) -> Result<[EndpointId; 2]> {
        ensure!(
            conn.remote_id() == self.remote && self.local != self.remote && conn.alpn() == ALPN,
            "Locally pinned identity/ALPN"
        );
        ensure!(
            conn.side()
                == if initiator {
                    Side::Client
                } else {
                    Side::Server
                },
            "Actual connection direction"
        );
        Ok(if initiator {
            [self.local, self.remote]
        } else {
            [self.remote, self.local]
        })
    }
}

// No peer-selected sizes or optional profile fields. All reserved bytes are zero.
fn opening(ids: [EndpointId; 2], first: [u8; 32], second: [u8; 32]) -> [u8; OPEN_BYTES] {
    let mut raw = [0; OPEN_BYTES];
    raw[..8].copy_from_slice(b"IL15SES1");
    raw[8] = if second == [0; 32] { 1 } else { 2 };
    raw[9] = 1; // Client produces generated records; server receives them.
    raw[16..48].copy_from_slice(ids[0].as_bytes());
    raw[48..80].copy_from_slice(ids[1].as_bytes());
    raw[80..112].copy_from_slice(&first);
    raw[112..144].copy_from_slice(&second);
    for (slot, value) in raw[144..180].chunks_exact_mut(4).zip([
        PROFILE,
        F as u32,
        LENGTH as u32,
        LAST as u32,
        WINDOW as u32,
        (WINDOW * LENGTH) as u32,
        LIFE.as_millis() as u32,
        SESSION.as_millis() as u32,
        LIFE.as_millis() as u32,
    ]) {
        slot.copy_from_slice(&value.to_be_bytes());
    }
    raw[180] = 2; // Exactly two client-initiated bidirectional streams.
    raw[181] = 1; // Generated exact-byte codec, never a media decoder.
    raw[192..200].copy_from_slice(&4u64.to_be_bytes());
    raw
}

fn check_open(raw: &[u8], ids: [EndpointId; 2], first: [u8; 32], second: [u8; 32]) -> Result<()> {
    ensure!(
        first != [0; 32] && (second == [0; 32] || second != first),
        "Fresh distinct nonces"
    );
    ensure!(
        raw == opening(ids, first, second),
        "Exact SessionOpen identity/direction/profile/nonces"
    );
    Ok(())
}

#[derive(Clone, Copy)]
pub(super) struct Session {
    transcript: [u8; OPEN_BYTES],
    pub session: [u8; 16],
    pub wire: WireContext,
}

impl Session {
    fn negotiated(conn: &Connection, transcript: [u8; OPEN_BYTES]) -> Result<Self> {
        let mut session = [0; 16];
        conn.export_keying_material(
            &mut session,
            b"intralink-test-v15-sliding-session",
            &transcript,
        )
        .map_err(|error| anyhow::anyhow!("v15 session TLS exporter: {error:?}"))?;
        Ok(Self {
            transcript,
            session,
            wire: WireContext::new(session, PROFILE, F)?,
        })
    }

    pub fn hello(self, lane: u8) -> [u8; BIND_BYTES] {
        let mut raw = [0; BIND_BYTES];
        raw[..OPEN_BYTES].copy_from_slice(&self.transcript);
        raw[..8].copy_from_slice(b"IL15BND1");
        raw[208..224].copy_from_slice(&self.session);
        raw[224] = lane;
        raw[232..240].copy_from_slice(&(u64::from(lane) * 4).to_be_bytes());
        raw
    }

    pub fn check_lane(self, raw: &[u8], lane: u8) -> Result<()> {
        ensure!(
            lane <= 1 && raw == self.hello(lane),
            "Exact session/profile/lane binding"
        );
        Ok(())
    }

    // Separate grammar from Repair; exact echo also binds the one retirement to
    // the oldest record, epoch, last admission and actual stream. No mask authority.
    pub fn retirement(self, m: Manifest) -> [u8; 52] {
        let mut raw = [0; 52];
        raw[..8].copy_from_slice(b"IL15RET1");
        raw[8..24].copy_from_slice(&self.session);
        raw[24..28].copy_from_slice(&PROFILE.to_be_bytes());
        raw[28..32].copy_from_slice(&(m.sequence as u32).to_be_bytes());
        raw[32..36].copy_from_slice(&m.epoch.to_be_bytes());
        raw[36..44].copy_from_slice(&4u64.to_be_bytes());
        raw[44..48].copy_from_slice(&1u32.to_be_bytes());
        raw[48..52].copy_from_slice(&5u32.to_be_bytes()); // Last admitted record.
        raw
    }

    pub fn check_retirement(self, raw: &[u8], m: Manifest) -> Result<()> {
        ensure!(raw == self.retirement(m), "Exact secondary retirement/echo");
        Ok(())
    }
}

pub(super) fn check_stream(tx: &SendStream, rx: &RecvStream, lane: u8) -> Result<()> {
    ensure!(
        lane <= 1 && tx.id() == rx.id() && u64::from(tx.id()) == u64::from(lane) * 4,
        "Exact actual stream identity/direction"
    );
    Ok(())
}

pub(super) async fn negotiate(
    conn: &Connection,
    pins: Pins,
    initiator: bool,
    fault: Fault,
) -> Result<(Session, SendStream, RecvStream)> {
    let ids = pins.ordered(conn, initiator)?;
    let (mut tx, mut rx) = if initiator {
        conn.open_bi().await?
    } else {
        conn.accept_bi().await?
    };
    let mut guard = FailClosed { conn, armed: true };
    check_stream(&tx, &rx, 0)?;
    let nonce = *SecretKey::generate().public().as_bytes();
    ensure!(nonce != [0; 32], "Nonzero local nonce");
    let mut raw = [0; OPEN_BYTES];
    let transcript = if initiator {
        let mut offer = opening(ids, nonce, [0; 32]);
        match fault {
            Fault::WrongProfile => offer[147] ^= 1,
            Fault::WrongIdentity => offer[16] ^= 1,
            Fault::WrongRole => offer[9] = 2,
            Fault::OldHandshake => offer[7] = b'0',
            Fault::ZeroNonce => offer[80..112].fill(0),
            _ => {}
        }
        tx.write_all(&offer).await?;
        rx.read_exact(&mut raw).await?;
        let second = raw[112..144].try_into()?;
        ensure!(second != [0; 32], "Missing responder nonce");
        check_open(&raw, ids, nonce, second)?;
        let mut echo = raw;
        if fault == Fault::WrongConfirmation {
            echo[112] ^= 1;
        }
        tx.write_all(&echo).await?; // Exact echo of both nonces and the full approval.
        if fault == Fault::ReplayHandshake {
            tx.write_all(&raw).await?;
        }
        raw
    } else {
        rx.read_exact(&mut raw).await?;
        let first = raw[80..112].try_into()?;
        check_open(&raw, ids, first, [0; 32])?;
        ensure!(nonce != first, "Distinct responder nonce");
        let answer = opening(ids, first, nonce);
        let mut sent = answer;
        if fault == Fault::WrongNonceEcho {
            sent[80] ^= 1;
        }
        tx.write_all(&sent).await?;
        rx.read_exact(&mut raw).await?;
        ensure!(raw == answer, "Exact SessionOpen echo");
        if fault == Fault::LostHandshakeAck {
            std::future::pending::<()>().await;
        }
        answer
    };
    let binding = Session::negotiated(conn, transcript)?;
    // The responder's control binding is the final ACK; neither side can use a
    // secondary or admit a record until the primary transcript has been echoed.
    let expected = binding.hello(0);
    let mut echo = [0; BIND_BYTES];
    if initiator {
        rx.read_exact(&mut echo).await?;
        binding.check_lane(&echo, 0)?;
        let mut sent = expected;
        if fault == Fault::WrongSession {
            sent[208] ^= 1;
        }
        tx.write_all(&sent).await?;
    } else {
        let mut sent = expected;
        if fault == Fault::WrongEcho {
            sent[208] ^= 1;
        }
        tx.write_all(&sent).await?;
        rx.read_exact(&mut echo).await?;
        binding.check_lane(&echo, 0)?;
    }
    guard.armed = false;
    Ok((binding, tx, rx))
}

#[test]
fn independently_written_session_open_and_retirement_bytes() -> Result<()> {
    let ids = [
        SecretKey::generate().public(),
        SecretKey::generate().public(),
    ];
    // Frozen grammar/profile values, deliberately not produced by opening().
    let mut raw = [0; 208];
    raw[..10].copy_from_slice(b"IL15SES1\x01\x01");
    raw[16..48].copy_from_slice(ids[0].as_bytes());
    raw[48..80].copy_from_slice(ids[1].as_bytes());
    raw[80..112].fill(7);
    raw[144..184].copy_from_slice(&[
        0, 0, 21, 4, 0, 0, 128, 0, 0, 1, 0, 17, 0, 0, 0, 6, 0, 0, 0, 4, 0, 4, 0, 68, 0, 0, 11, 184,
        0, 0, 39, 16, 0, 0, 11, 184, 2, 1, 0, 0,
    ]);
    raw[199] = 4;
    check_open(&raw, ids, [7; 32], [0; 32])?;
    assert!(check_open(&raw[..207], ids, [7; 32], [0; 32]).is_err());
    assert!(check_open(&[raw.as_slice(), &[0]].concat(), ids, [7; 32], [0; 32]).is_err());
    for offset in [
        0, 7, 8, 9, 10, 15, 16, 48, 80, 112, 147, 151, 155, 159, 163, 167, 171, 175, 179, 180, 181,
        182, 191, 199, 207,
    ] {
        let mut bad = raw;
        bad[offset] ^= 1;
        assert!(
            check_open(&bad, ids, [7; 32], [0; 32]).is_err(),
            "offset {offset}"
        );
    }
    assert!(check_open(&raw, [ids[1], ids[0]], [7; 32], [0; 32]).is_err());
    raw[80..112].fill(0);
    assert!(check_open(&raw, ids, [0; 32], [0; 32]).is_err());
    raw[80..112].fill(7);
    raw[8] = 2;
    raw[112..144].fill(8);
    check_open(&raw, ids, [7; 32], [8; 32])?;
    assert!(check_open(&raw, ids, [9; 32], [8; 32]).is_err());
    assert!(check_open(&raw, ids, [7; 32], [7; 32]).is_err());
    let binding = Session {
        transcript: raw,
        session: [9; 16],
        wire: WireContext::new([9; 16], PROFILE, F)?,
    };
    let mut retirement = [0; 52];
    retirement[..8].copy_from_slice(b"IL15RET1");
    retirement[8..24].fill(9);
    retirement[26] = 21;
    retirement[27] = 4;
    retirement[51] = 5;
    retirement[31] = 1;
    retirement[35] = 1;
    retirement[43] = 4;
    retirement[47] = 1;
    assert_eq!(retirement, binding.retirement(manifest(1)));
    assert!(binding.wire.decode_control(&retirement).is_err());
    binding.check_retirement(&retirement, manifest(1))?;
    for offset in 0..retirement.len() {
        let mut bad = retirement;
        bad[offset] ^= 1;
        assert!(
            binding.check_retirement(&bad, manifest(1)).is_err(),
            "retirement {offset}"
        );
    }
    assert!(
        binding
            .check_retirement(&retirement[..51], manifest(1))
            .is_err()
    );
    assert!(
        binding
            .check_retirement(&[retirement.as_slice(), &[0]].concat(), manifest(1))
            .is_err()
    );
    assert!(binding.check_retirement(&retirement, manifest(2)).is_err());
    assert!(
        binding
            .check_retirement(
                &retirement,
                Manifest {
                    epoch: 2,
                    ..manifest(1)
                }
            )
            .is_err()
    );
    Ok(())
}
