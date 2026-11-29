//! Per-record authenticated stream exchange. Workers own exactly one payload,
//! never a codec, publication authority or additional logical credit.
use super::*;
use crate::stripe_window::Manifest;
use window_wire::{FRAGMENT, HEADER_BYTES, extent, fragment_header, mask, request, write_fragment};

pub(super) const SECONDARY_BUDGET: Duration = Duration::from_millis(750);

pub(super) struct Completion {
    pub payload: Vec<u8>,
    pub present: u64,
    pub repaired_bytes: u64,
    pub repair_us: u64,
    pub timing: Option<(u64, u64)>,
}

pub(super) struct Record {
    pub manifest: Manifest,
    pub selection: u64,
    pub payload: Vec<u8>,
    pub adaptive: bool,
}

impl Record {
    fn sequence(&self) -> u32 {
        self.manifest.sequence as u32
    }
}

pub(super) struct Pair<T> {
    pub primary: (SendStream, RecvStream),
    pub secondary: Option<T>,
    pub secondary_connection: Connection,
    #[cfg(test)]
    pub primary_connection: Connection,
}

fn close_secondary(connection: &Connection) {
    if connection.close_reason().is_none() {
        connection.close(0u32.into(), b"sliding secondary retired");
    }
}

async fn write_ranges(
    stream: &mut SendStream,
    record: &Record,
    selection: u64,
    fault: Fault,
) -> Result<()> {
    for index in 0..record.payload.len().div_ceil(FRAGMENT) {
        if selection & (1u64 << index) != 0 {
            write_fragment(stream, record.sequence(), index, &record.payload, fault).await?;
        }
    }
    Ok(())
}

fn repair_bytes(length: usize, selection: u64) -> u64 {
    (0..length.div_ceil(FRAGMENT))
        .filter(|index| selection & (1u64 << index) != 0)
        .map(|index| extent(length, index).len() as u64)
        .sum()
}

pub(super) async fn send(
    mut streams: Pair<SendStream>,
    record: Record,
    fault: Fault,
) -> Result<Completion> {
    let primary = async {
        #[cfg(test)]
        if fault == Fault::SlowPrimary {
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        write_ranges(&mut streams.primary.0, &record, !record.selection, fault).await
    };
    let secondary = async {
        if let Some(stream) = streams.secondary.as_mut() {
            let result = timeout(SECONDARY_BUDGET, async {
                #[cfg(test)]
                if fault == Fault::Delayed {
                    tokio::time::sleep(SECONDARY_BUDGET * 2).await;
                }
                #[cfg(test)]
                if fault == Fault::SlowSecondary {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                }
                #[cfg(test)]
                if fault == Fault::SlidingSecondaryPartial {
                    // Deliver one intact secondary fragment, then an actual
                    // truncated fragment followed by a FIN on this QUIC stream.
                    ensure!(
                        record.payload.len() >= 4 * FRAGMENT
                            && record.selection == adaptive::Share::Equal.mask(),
                        "Invalid partial test profile"
                    );
                    write_fragment(stream, record.sequence(), 1, &record.payload, Fault::None)
                        .await?;
                    let data = &record.payload[extent(record.payload.len(), 3)];
                    stream
                        .write_all(&fragment_header(record.sequence(), 3, data.len()))
                        .await?;
                    stream.write_all(&data[..data.len() / 2]).await?;
                    stream.finish()?;
                    return Ok::<(), anyhow::Error>(());
                }
                write_ranges(stream, &record, record.selection, Fault::None).await?;
                stream.finish()?;
                Ok::<(), anyhow::Error>(())
            })
            .await;
            if !matches!(result, Ok(Ok(()))) {
                close_secondary(&streams.secondary_connection);
            }
        }
        Ok::<(), anyhow::Error>(())
    };
    tokio::try_join!(primary, secondary)?;
    let mut raw = [0; 16];
    streams.primary.1.read_exact(&mut raw).await?;
    let bits = u64::from_be_bytes(raw[8..].try_into()?);
    ensure!(
        raw == request(record.sequence(), bits)
            && bits & !(mask(record.payload.len()) & record.selection) == 0,
        "Invalid sliding repair bitmap"
    );
    let timing = if record.adaptive {
        let mut timing = [0; 16];
        streams.primary.1.read_exact(&mut timing).await?;
        Some(adaptive::parse_timing(timing)?)
    } else {
        None
    };
    // A second request, trailing byte or missing FIN is terminal.
    streams.primary.1.read_to_end(0).await?;
    let started = Instant::now();
    if bits != 0 {
        close_secondary(&streams.secondary_connection);
        #[cfg(test)]
        if fault == Fault::PrimaryDuringRepair {
            streams
                .primary_connection
                .close(9u32.into(), b"fixture lost primary");
        }
        write_ranges(&mut streams.primary.0, &record, bits, Fault::None).await?;
    }
    #[cfg(test)]
    if fault == Fault::ExtraPrimaryByte {
        streams.primary.0.write_all(&[7]).await?;
    }
    streams.primary.0.finish()?;
    Ok(Completion {
        repaired_bytes: repair_bytes(record.payload.len(), bits),
        repair_us: if bits == 0 {
            0
        } else {
            started.elapsed().as_micros() as u64
        },
        present: mask(record.payload.len()),
        timing,
        payload: record.payload,
    })
}

type Range<'a> = (usize, &'a mut [u8]);

// A failed secondary read can leave a partial fragment in its destination.
// The bit is only set after a complete read; repair overwrites that entire
// canonical fragment, without touching any successfully received fragment.
async fn read_ranges(
    stream: &mut RecvStream,
    sequence: u32,
    ranges: &mut [Range<'_>],
    present: &mut u64,
    secondary: bool,
) -> Result<bool> {
    for (index, bytes) in ranges {
        let mut raw = [0; HEADER_BYTES];
        if let Err(error) = stream.read_exact(&mut raw).await {
            if secondary {
                return Ok(false);
            }
            return Err(error.into());
        }
        ensure!(
            raw == fragment_header(sequence, *index, bytes.len()),
            "Invalid sliding fragment identity or extent"
        );
        if let Err(error) = stream.read_exact(bytes).await {
            if secondary {
                return Ok(false);
            }
            return Err(error.into());
        }
        *present |= 1u64 << *index;
    }
    if secondary {
        match stream.read(&mut [0; 1]).await {
            Ok(None) => {}
            Ok(Some(_)) => anyhow::bail!("Trailing secondary record data"),
            Err(_) => return Ok(false),
        }
    }
    Ok(true)
}

pub(super) async fn receive(
    mut streams: Pair<RecvStream>,
    mut record: Record,
    fault: Fault,
) -> Result<Completion> {
    #[cfg(not(test))]
    let _ = fault;
    let sequence = record.sequence();
    let expected = mask(record.payload.len());
    let mut primary_present = 0;
    let mut secondary_present = 0;
    let (primary_time, secondary_time) = {
        let (mut secondary, mut primary): (Vec<Range<'_>>, Vec<Range<'_>>) = record
            .payload
            .chunks_mut(FRAGMENT)
            .enumerate()
            .partition(|(index, _)| record.selection & (1u64 << index) != 0);
        let read_primary = async {
            let started = Instant::now();
            let ok = read_ranges(
                &mut streams.primary.1,
                sequence,
                &mut primary,
                &mut primary_present,
                false,
            )
            .await?;
            Ok::<_, anyhow::Error>((ok, started.elapsed()))
        };
        let read_secondary = async {
            let started = Instant::now();
            let Some(stream) = streams.secondary.as_mut() else {
                return Ok::<_, anyhow::Error>((record.selection == 0, started.elapsed()));
            };
            let ok = match timeout(
                SECONDARY_BUDGET,
                read_ranges(
                    stream,
                    sequence,
                    &mut secondary,
                    &mut secondary_present,
                    true,
                ),
            )
            .await
            {
                Ok(result) => result?,
                Err(_) => false,
            };
            Ok::<_, anyhow::Error>((ok, started.elapsed()))
        };
        let ((primary_ok, primary_time), (secondary_ok, secondary_time)) =
            tokio::try_join!(read_primary, read_secondary)?;
        ensure!(
            primary_ok && primary_present == expected & !record.selection,
            "Incomplete primary record"
        );
        if !secondary_ok {
            close_secondary(&streams.secondary_connection);
        }
        (primary_time, secondary_time)
    };
    let missing = expected & !(primary_present | secondary_present);
    ensure!(missing & !record.selection == 0, "Missing primary fragment");
    let started = Instant::now();
    let requested = missing;
    #[cfg(test)]
    let requested = if fault == Fault::BadRepairMask {
        requested | 1
    } else {
        requested
    };
    streams
        .primary
        .0
        .write_all(&request(sequence, requested))
        .await?;
    #[cfg(test)]
    if fault == Fault::RepeatedRepair {
        streams
            .primary
            .0
            .write_all(&request(sequence, requested))
            .await?;
    }
    let timing = if record.adaptive {
        let timing = adaptive::timing(primary_time, secondary_time);
        #[cfg(test)]
        let timing = if fault == Fault::BadTiming {
            [0; 16]
        } else {
            timing
        };
        streams.primary.0.write_all(&timing).await?;
        // Preserve a malformed test report through FIN so the host rejects it.
        Some((
            primary_time.as_micros().max(1) as u64,
            secondary_time.as_micros().max(1) as u64,
        ))
    } else {
        None
    };
    streams.primary.0.finish()?;
    let mut repaired = 0;
    if missing != 0 {
        let mut ranges: Vec<Range<'_>> = record
            .payload
            .chunks_mut(FRAGMENT)
            .enumerate()
            .filter(|(index, _)| missing & (1u64 << index) != 0)
            .collect();
        ensure!(
            read_ranges(
                &mut streams.primary.1,
                sequence,
                &mut ranges,
                &mut repaired,
                false
            )
            .await?,
            "Incomplete primary repair"
        );
        ensure!(repaired == missing, "Sliding repair extent mismatch");
    }
    streams.primary.1.read_to_end(0).await?;
    let present = primary_present | secondary_present | repaired;
    ensure!(present == expected, "Incomplete sliding record");
    // The receiver validates the codec only on the ordered owner, not here.
    Ok(Completion {
        repaired_bytes: repair_bytes(record.payload.len(), repaired),
        repair_us: if missing == 0 {
            0
        } else {
            started.elapsed().as_micros() as u64
        },
        present,
        timing,
        payload: record.payload,
    })
}
