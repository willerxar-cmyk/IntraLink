//! Generated-only evidence gate for future content-adaptive codec selection.
//! No encoder, production routing, negotiation or new on-wire codec.
type Result<T> = std::result::Result<T, &'static str>;
macro_rules! ensure {
    ($condition:expr, $message:expr) => {
        if !$condition {
            return Err($message);
        }
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Compact,
    Spatial,
    Temporal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Profile {
    width: u16,
    height: u16,
    fps: u16,
    fingerprint: u64,
}

#[derive(Clone, Copy, Debug)]
struct Limits {
    max_sparse_per_mille: u16,
    min_psnr_milli_db: u32,
    max_quality_loss_milli_db: u32,
    max_payload_bytes: u64,
    max_p95_us: u32,
    min_fps_milli: u32,
    min_savings_per_mille: u16,
    fresh_for_records: u64,
    consecutive_samples: u8,
}

#[derive(Clone, Copy, Debug)]
struct Content {
    generation: u64,
    exact_required: bool,
    changed: u32,
    total: u32,
}

#[derive(Clone, Copy, Debug)]
struct Measured {
    profile: Profile,
    generation: u64,
    observed_at: u64,
    frames: u32,
    payload_bytes: u64,
    psnr_milli_db: u32,
    p95_us: u32,
    fps_milli: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Proposal {
    mode: Mode,
    generation: u64,
    observed_at: u64,
    valid_until: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Decision {
    Keep(Mode),
    // Active codec is no longer safe; stop dependent records until a
    // locally verified boundary changes mode. Never silently downgrade.
    StopForBoundary(Mode),
    Offer(Proposal),
}

struct Gate {
    profile: Profile,
    limits: Limits,
    temporal_locally_approved: bool,
    active: Mode,
    epoch: u32,
    last_generation: Option<u64>,
    last_observation: Option<u64>,
    streak: u8,
    offered: Option<Proposal>,
}

impl Gate {
    fn new(profile: Profile, limits: Limits, temporal_locally_approved: bool) -> Result<Self> {
        ensure!(
            profile.width > 0
                && profile.height > 0
                && profile.fps > 0
                && profile.fps <= 60
                && profile.fingerprint != 0,
            "Invalid local profile"
        );
        ensure!(
            limits.max_sparse_per_mille <= 1000
                && limits.min_savings_per_mille <= 1000
                && limits.max_payload_bytes > 0
                && limits.max_p95_us > 0
                && limits.min_fps_milli > 0
                && limits.min_fps_milli <= u32::from(profile.fps) * 1000
                && limits.fresh_for_records > 0
                && limits.consecutive_samples > 0,
            "Invalid local evidence limits"
        );
        Ok(Self {
            profile,
            limits,
            temporal_locally_approved,
            active: Mode::Compact,
            epoch: 1,
            last_generation: None,
            last_observation: None,
            streak: 0,
            offered: None,
        })
    }

    fn eligible(&self, m: Measured, content: Content, now: u64) -> bool {
        m.profile == self.profile
            && m.generation == content.generation
            && m.observed_at <= now
            && now - m.observed_at <= self.limits.fresh_for_records
            && m.frames > 0
            && m.payload_bytes > 0
            && m.payload_bytes <= self.limits.max_payload_bytes
            && m.psnr_milli_db >= self.limits.min_psnr_milli_db
            && m.p95_us > 0
            && m.p95_us <= self.limits.max_p95_us
            && m.fps_milli >= self.limits.min_fps_milli
    }

    fn reset_evidence(&mut self) {
        self.streak = 0;
        self.last_observation = None;
        self.offered = None;
    }

    fn evaluate(
        &mut self,
        content: Content,
        now: u64,
        spatial: Option<Measured>,
        temporal: Option<Measured>,
    ) -> Result<Decision> {
        self.offered = None; // each proposal is tied to current evidence, never cached permission
        ensure!(
            content.generation > 0 && content.total > 0 && content.changed <= content.total,
            "Invalid content sample"
        );
        if self
            .last_generation
            .is_some_and(|generation| generation > content.generation)
        {
            self.reset_evidence();
            return Err("Stale content generation");
        }
        if self.last_generation != Some(content.generation) {
            self.reset_evidence();
            self.last_generation = Some(content.generation);
        }
        let exact = content.exact_required
            || u64::from(content.changed) * 1000
                <= u64::from(content.total) * u64::from(self.limits.max_sparse_per_mille);
        if exact {
            self.reset_evidence();
            return Ok(if self.active == Mode::Compact {
                Decision::Keep(Mode::Compact)
            } else {
                Decision::StopForBoundary(Mode::Compact)
            });
        }

        let spatial = spatial.filter(|m| self.eligible(*m, content, now));
        let temporal = temporal.filter(|m| self.eligible(*m, content, now));
        let pair = spatial.zip(temporal).filter(|(s, t)| {
            self.temporal_locally_approved
                && s.frames == t.frames
                && s.observed_at == t.observed_at
                && t.psnr_milli_db
                    .saturating_add(self.limits.max_quality_loss_milli_db)
                    >= s.psnr_milli_db
                && u128::from(t.payload_bytes) * 1000
                    <= u128::from(s.payload_bytes)
                        * u128::from(1000 - self.limits.min_savings_per_mille)
        });
        if let Some((_, t)) = pair {
            if self.last_observation.is_some_and(|old| t.observed_at < old) {
                self.reset_evidence();
                return Err("Out-of-order measurement");
            }
            if self.last_observation != Some(t.observed_at) {
                self.streak = self.streak.saturating_add(1);
                self.last_observation = Some(t.observed_at);
            }
            if self.active == Mode::Temporal {
                return Ok(Decision::Keep(Mode::Temporal));
            }
            if self.streak >= self.limits.consecutive_samples {
                let p = Proposal {
                    mode: Mode::Temporal,
                    generation: content.generation,
                    observed_at: t.observed_at,
                    valid_until: t.observed_at.saturating_add(self.limits.fresh_for_records),
                };
                self.offered = Some(p);
                return Ok(Decision::Offer(p));
            }
        } else {
            self.reset_evidence();
            if self.active == Mode::Temporal {
                return Ok(Decision::StopForBoundary(Mode::Compact));
            }
        }
        if self.active == Mode::Spatial && spatial.is_none() {
            return Ok(Decision::StopForBoundary(Mode::Compact));
        }
        if self.active == Mode::Compact
            && let Some(s) = spatial
        {
            let p = Proposal {
                mode: Mode::Spatial,
                generation: content.generation,
                observed_at: s.observed_at,
                valid_until: s.observed_at.saturating_add(self.limits.fresh_for_records),
            };
            self.offered = Some(p);
            return Ok(Decision::Offer(p));
        }
        Ok(Decision::Keep(self.active))
    }

    // Only local, drained and validated keyframe evidence can advance the
    // synthetic epoch. The proposal grants no permission to use a real codec.
    fn apply(
        &mut self,
        proposal: Proposal,
        now: u64,
        next_epoch: u32,
        drained: bool,
        keyframe_validated: bool,
    ) -> Result<()> {
        ensure!(
            self.offered == Some(proposal)
                && self.last_generation == Some(proposal.generation)
                && now >= proposal.observed_at
                && now <= proposal.valid_until
                && proposal.mode != self.active
                && self.epoch.checked_add(1) == Some(next_epoch)
                && drained
                && keyframe_validated,
            "Invalid codec transition"
        );
        self.active = proposal.mode;
        self.epoch = next_epoch;
        self.offered = None;
        Ok(())
    }

    fn return_exact(
        &mut self,
        next_epoch: u32,
        drained: bool,
        keyframe_validated: bool,
    ) -> Result<()> {
        ensure!(
            self.active != Mode::Compact
                && self.epoch.checked_add(1) == Some(next_epoch)
                && drained
                && keyframe_validated,
            "Invalid exact boundary"
        );
        self.active = Mode::Compact;
        self.epoch = next_epoch;
        self.reset_evidence();
        Ok(())
    }
}

fn profile() -> Profile {
    Profile {
        width: 1920,
        height: 1080,
        fps: 60,
        fingerprint: 17,
    }
}
fn limits() -> Limits {
    Limits {
        max_sparse_per_mille: 100,
        min_psnr_milli_db: 22000,
        max_quality_loss_milli_db: 500,
        max_payload_bytes: 400_000_000,
        max_p95_us: 30_000,
        min_fps_milli: 60_000,
        min_savings_per_mille: 100,
        fresh_for_records: 8,
        consecutive_samples: 3,
    }
}
fn dense() -> Content {
    Content {
        generation: 1,
        exact_required: false,
        changed: 1000,
        total: 1000,
    }
}
fn sample(now: u64, bytes: u64) -> Measured {
    Measured {
        profile: profile(),
        generation: 1,
        observed_at: now,
        frames: 120,
        payload_bytes: bytes,
        psnr_milli_db: 30000,
        p95_us: 15000,
        fps_milli: 60_000,
    }
}
fn offer(d: Decision) -> Proposal {
    match d {
        Decision::Offer(p) => p,
        _ => panic!("Expected evidence-backed offer: {d:?}"),
    }
}

#[test]
fn exact_ui_and_sparse_never_offer_lossy_candidates() -> Result<()> {
    let mut g = Gate::new(profile(), limits(), true)?;
    for c in [
        Content {
            exact_required: true,
            ..dense()
        },
        Content {
            changed: 10,
            ..dense()
        },
    ] {
        assert_eq!(
            g.evaluate(c, 1, Some(sample(1, 100)), Some(sample(1, 10)))?,
            Decision::Keep(Mode::Compact)
        );
    }
    Ok(())
}
#[test]
fn nonrepeating_slow_and_unapproved_temporal_are_never_admitted() -> Result<()> {
    for approved in [false, true] {
        let mut g = Gate::new(profile(), limits(), approved)?;
        for now in 1..=5 {
            let s = sample(now, 299_784_796);
            let mut t = sample(now, 272_037_115);
            if approved {
                t.fps_milli = 17_646;
            }
            let p = offer(g.evaluate(dense(), now, Some(s), Some(t))?);
            assert_eq!(p.mode, Mode::Spatial);
        }
    }
    Ok(())
}
#[test]
fn independent_fresh_measurements_and_drained_epoch_gate_temporal() -> Result<()> {
    let mut g = Gate::new(profile(), limits(), true)?;
    let mut p = offer(g.evaluate(dense(), 1, Some(sample(1, 100)), Some(sample(1, 60)))?);
    assert_eq!(p.mode, Mode::Spatial);
    g.apply(p, 1, 2, true, true)?;
    for _ in 0..5 {
        assert_eq!(
            g.evaluate(dense(), 1, Some(sample(1, 100)), Some(sample(1, 60)))?,
            Decision::Keep(Mode::Spatial)
        );
    }
    assert_eq!(
        g.evaluate(dense(), 2, Some(sample(2, 100)), Some(sample(2, 60)))?,
        Decision::Keep(Mode::Spatial)
    );
    p = offer(g.evaluate(dense(), 3, Some(sample(3, 100)), Some(sample(3, 60)))?);
    assert_eq!(p.mode, Mode::Temporal);
    assert!(g.apply(p, 3, 3, false, true).is_err());
    assert!(g.apply(p, 3, 3, true, false).is_err());
    assert!(g.apply(p, 3, 4, true, true).is_err());
    assert!(g.apply(p, 12, 3, true, true).is_err());
    g.apply(p, 3, 3, true, true)?;
    assert_eq!(
        g.evaluate(dense(), 4, Some(sample(4, 100)), Some(sample(4, 60)))?,
        Decision::Keep(Mode::Temporal)
    );
    assert_eq!(
        g.evaluate(
            Content {
                exact_required: true,
                ..dense()
            },
            5,
            None,
            None
        )?,
        Decision::StopForBoundary(Mode::Compact)
    );
    assert!(g.return_exact(4, false, true).is_err());
    g.return_exact(4, true, true)?;
    assert_eq!(g.active, Mode::Compact);
    Ok(())
}
#[test]
fn stale_mismatched_or_quality_failed_measurements_clear_streak() -> Result<()> {
    let mut g = Gate::new(profile(), limits(), true)?;
    let p = offer(g.evaluate(dense(), 1, Some(sample(1, 100)), Some(sample(1, 60)))?);
    g.apply(p, 1, 2, true, true)?;
    for now in 2..=8 {
        let s = sample(now, 100);
        let mut t = sample(now, 60);
        match now {
            2 => t.profile.fingerprint = 19,
            3 => t.generation = 2,
            4 => t.frames = 119,
            5 => t.psnr_milli_db = 28000,
            6 => t.payload_bytes = 95,
            7 => t.p95_us = 30001,
            _ => t.observed_at = now + 1,
        }
        assert_eq!(
            g.evaluate(dense(), now, Some(s), Some(t))?,
            Decision::Keep(Mode::Spatial)
        );
        assert_eq!(g.streak, 0);
    }
    assert_eq!(
        g.evaluate(dense(), 100, Some(sample(1, 100)), Some(sample(1, 60)))?,
        Decision::StopForBoundary(Mode::Compact)
    );
    Ok(())
}
#[test]
fn invalid_local_limits_and_content_fail_closed() -> Result<()> {
    assert!(
        Gate::new(
            profile(),
            Limits {
                consecutive_samples: 0,
                ..limits()
            },
            true
        )
        .is_err()
    );
    let mut g = Gate::new(profile(), limits(), true)?;
    let p = offer(g.evaluate(dense(), 1, Some(sample(1, 100)), Some(sample(1, 60)))?);
    assert!(
        g.evaluate(
            Content {
                changed: 1001,
                ..dense()
            },
            2,
            None,
            None
        )
        .is_err()
    );
    assert!(g.apply(p, 2, 2, true, true).is_err());
    Ok(())
}
