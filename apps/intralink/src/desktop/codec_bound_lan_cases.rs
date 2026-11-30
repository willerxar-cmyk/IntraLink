use super::*;

#[derive(Clone, Copy)]
pub(super) struct Case {
    pub(super) policy: TrialPolicy,
    pub(super) dense: bool,
    pub(super) trial: usize,
    pub(super) records: usize,
    pub(super) adaptive: bool,
}

pub(super) fn cases(precise: bool, adaptive_comparison: bool) -> Vec<Case> {
    let policies = [
        TrialPolicy::new(false, precise, 8),
        TrialPolicy::new(true, precise, 8),
        TrialPolicy::new(true, precise, 4),
        TrialPolicy::new(true, precise, 2),
        TrialPolicy::new(true, precise, 1),
    ];
    let mut cases = Vec::new();
    if adaptive_comparison {
        // Same v14 ALPN, quality, pacing and content, longer matched trials.
        let choices = [(8, false), (2, false), (8, true)];
        for dense in [false, true] {
            for repetition in 0..2 {
                for i in 0..choices.len() {
                    let index = if repetition == 0 {
                        i
                    } else {
                        choices.len() - 1 - i
                    };
                    let (limit, adaptive) = choices[index];
                    cases.push(Case {
                        policy: TrialPolicy::new(true, precise, limit),
                        dense,
                        trial: repetition * choices.len() + i + 1,
                        records: ADAPTIVE_RECORDS,
                        adaptive,
                    });
                }
            }
        }
        return cases;
    }
    for dense in [false, true] {
        for repetition in 0..2 {
            for i in 0..policies.len() {
                let index = if repetition == 0 {
                    i
                } else {
                    policies.len() - 1 - i
                };
                cases.push(Case {
                    policy: policies[index],
                    dense,
                    trial: repetition * policies.len() + i + 1,
                    records: LAN_RECORDS,
                    adaptive: false,
                });
            }
        }
    }
    cases
}
