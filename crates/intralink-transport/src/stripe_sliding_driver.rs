//! Admission and authenticated record-stream binding.
use super::*;

fn admission(manifest: Manifest, tag: u8) -> [u8; ADMISSION_BYTES] {
    let mut wire = [0; ADMISSION_BYTES];
    wire[..MANIFEST_BYTES].copy_from_slice(&manifest_wire(manifest));
    wire[MANIFEST_BYTES] = tag;
    wire
}

fn end_marker(sequence: u32) -> [u8; ADMISSION_BYTES] {
    let mut wire = [0; ADMISSION_BYTES];
    wire[..4].copy_from_slice(&sequence.to_be_bytes());
    wire
}

pub(super) fn receipt(sequence: u32, retired: bool) -> [u8; RECEIPT_BYTES] {
    let mut wire = [0; RECEIPT_BYTES];
    wire[..8].copy_from_slice(&ack(sequence));
    wire[8] = u8::from(retired);
    wire
}

pub(super) fn is_retired(connection: &Connection) -> bool {
    connection.close_reason().is_some()
}

fn retire(connection: &Connection) {
    if !is_retired(connection) {
        connection.close(0u32.into(), b"sliding secondary retired");
    }
}

pub(super) struct Driver<'a> {
    pub(super) primary: &'a Connection,
    pub(super) secondary: Connection,
    pub(super) tx: SendStream,
    pub(super) rx: RecvStream,
    pub(super) config: Config,
    pub(super) peer_retired: bool,
}

impl Driver<'_> {
    pub(super) async fn host_admit(
        &mut self,
        manifest: Manifest,
        share: Option<Share>,
        cut: bool,
        fault: Fault,
    ) -> Result<Pair<SendStream>> {
        let active = share.is_some();
        let tag = if self.config.mode.continuous_adaptive() {
            share.map_or(0, Share::tag)
        } else {
            u8::from(active)
        };
        #[cfg(test)]
        let tag = if fault == Fault::SlidingBadShare {
            4
        } else {
            tag
        };
        let wire = admission(manifest, tag);
        self.tx.write_all(&wire).await?;
        let mut echoed = [0; ADMISSION_BYTES];
        self.rx.read_exact(&mut echoed).await?;
        ensure!(echoed == wire, "Sliding admission confirmation mismatch");
        // The exact echo is still a hard admission fence. After it,
        // establish the two independent lane bindings concurrently.
        let primary = async {
            let (mut tx, rx) = self.primary.open_bi().await?;
            let binding = wire;
            #[cfg(test)]
            let binding = if fault == Fault::BadRecordBinding {
                let mut wrong = wire;
                wrong[0] ^= 1;
                wrong
            } else {
                binding
            };
            tx.write_all(&binding).await?;
            Ok::<_, anyhow::Error>((tx, rx))
        };
        #[cfg(not(test))]
        let _ = fault;
        let secondary = async {
            let stream = if active && !cut && !is_retired(&self.secondary) {
                match timeout(SECONDARY_BUDGET, async {
                    let mut stream = self.secondary.open_uni().await?;
                    let binding = wire;
                    #[cfg(test)]
                    let binding = if fault == Fault::BadSecondaryBinding {
                        let mut wrong = wire;
                        wrong[0] ^= 1;
                        wrong
                    } else {
                        binding
                    };
                    stream.write_all(&binding).await?;
                    Ok::<_, anyhow::Error>(stream)
                })
                .await
                {
                    Ok(Ok(stream)) => Some(stream),
                    _ => {
                        retire(&self.secondary);
                        None
                    }
                }
            } else {
                None
            };
            Ok::<_, anyhow::Error>(stream)
        };
        let (primary, secondary) = tokio::try_join!(primary, secondary)?;
        if cut {
            retire(&self.secondary);
        }
        Ok(Pair {
            primary,
            secondary,
            secondary_connection: self.secondary.clone(),
            #[cfg(test)]
            primary_connection: self.primary.clone(),
        })
    }

    pub(super) async fn viewer_admit(
        &mut self,
        sequence: u32,
        window: &mut Window,
        announced_retired: &mut bool,
        fault: Fault,
    ) -> Result<(Manifest, Option<Share>, Pair<RecvStream>)> {
        let mut wire = [0; ADMISSION_BYTES];
        self.rx.read_exact(&mut wire).await?;
        let tag = wire[MANIFEST_BYTES];
        let share = if tag == 0 {
            None
        } else if self.config.mode.continuous_adaptive() {
            Some(Share::parse(tag)?)
        } else {
            ensure!(tag == 1, "Invalid sliding lane state");
            Some(Share::Equal)
        };
        let active = share.is_some();
        ensure!(
            !active || !*announced_retired,
            "Invalid sliding lane reactivation"
        );
        let manifest = parse_manifest(wire[..MANIFEST_BYTES].try_into()?, sequence, self.config)?;
        window.reserve_detached(manifest, Clock::now())?;
        if !active {
            *announced_retired = true;
            retire(&self.secondary);
        }
        let echoed = wire;
        #[cfg(test)]
        let echoed = if fault == Fault::BadAdmission {
            let mut wrong = wire;
            wrong[0] ^= 1;
            wrong
        } else {
            echoed
        };
        #[cfg(not(test))]
        let _ = fault;
        self.tx.write_all(&echoed).await?;
        // Neither lane may consume payload before both binding checks
        // finish. Secondary timeout is independent of primary progress.
        let primary = async {
            let (tx, mut rx) = self.primary.accept_bi().await?;
            let mut binding = [0; ADMISSION_BYTES];
            rx.read_exact(&mut binding).await?;
            ensure!(binding == wire, "Sliding primary binding mismatch");
            Ok::<_, anyhow::Error>((tx, rx))
        };
        let secondary = async {
            let stream = if active && !is_retired(&self.secondary) {
                match timeout(SECONDARY_BUDGET, async {
                    let Ok(mut stream) = self.secondary.accept_uni().await else {
                        return Ok(None);
                    };
                    let mut binding = [0; ADMISSION_BYTES];
                    if stream.read_exact(&mut binding).await.is_err() {
                        return Ok(None);
                    }
                    ensure!(binding == wire, "Sliding secondary binding mismatch");
                    Ok::<_, anyhow::Error>(Some(stream))
                })
                .await
                {
                    Ok(Ok(Some(stream))) => Some(stream),
                    Ok(Err(error)) => return Err(error),
                    _ => {
                        retire(&self.secondary);
                        None
                    }
                }
            } else {
                None
            };
            Ok::<_, anyhow::Error>(stream)
        };
        let (primary, secondary) = tokio::try_join!(primary, secondary)?;
        Ok((
            manifest,
            share,
            Pair {
                primary,
                secondary,
                secondary_connection: self.secondary.clone(),
                #[cfg(test)]
                primary_connection: self.primary.clone(),
            },
        ))
    }

    pub(super) async fn read_receipt(&mut self, sequence: u32) -> Result<()> {
        let mut wire = [0; RECEIPT_BYTES];
        self.rx.read_exact(&mut wire).await?;
        let retired = wire[8] == 1;
        ensure!(
            wire == receipt(sequence, retired) && (!self.peer_retired || retired),
            "Invalid sliding ordered receipt"
        );
        if retired {
            self.peer_retired = true;
            retire(&self.secondary);
        }
        Ok(())
    }

    pub(super) async fn host_end(&mut self, fault: Fault) -> Result<()> {
        let sequence = u32::from(self.config.records) + 1;
        let wire = end_marker(sequence);
        #[cfg(test)]
        let wire = if fault == Fault::BadEnd {
            end_marker(sequence + 1)
        } else {
            wire
        };
        #[cfg(not(test))]
        let _ = fault;
        self.tx.write_all(&wire).await?;
        self.read_receipt(sequence).await?;
        self.rx.read_to_end(0).await?;
        self.tx.finish()?;
        ensure!(
            self.tx.stopped().await?.is_none(),
            "Sliding End control reset"
        );
        Ok(())
    }

    pub(super) async fn viewer_end(&mut self, window: &mut Window) -> Result<()> {
        let sequence = u32::from(self.config.records) + 1;
        let mut wire = [0; ADMISSION_BYTES];
        self.rx.read_exact(&mut wire).await?;
        ensure!(wire == end_marker(sequence), "Invalid sliding End");
        window.finish((sequence - 1) as usize, Clock::now())?;
        self.tx
            .write_all(&receipt(sequence, is_retired(&self.secondary)))
            .await?;
        self.tx.finish()?;
        self.rx.read_to_end(0).await?;
        Ok(())
    }
}
