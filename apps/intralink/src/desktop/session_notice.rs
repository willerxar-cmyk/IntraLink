//! Local-only recovery notice for uncertain remote input termination.
//! Do not infer that the CLIENT released input merely because BASE closed.

#[derive(Debug)]
pub(super) struct InputUnconfirmed;
impl std::fmt::Display for InputUnconfirmed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Input ownership or termination not confirmed; check CLIENT")
    }
}
impl std::error::Error for InputUnconfirmed {}

#[derive(Debug)]
pub(super) struct NoActiveLocalDisplay;
impl std::fmt::Display for NoActiveLocalDisplay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("No active local display available for sharing")
    }
}
impl std::error::Error for NoActiveLocalDisplay {}

#[cfg(any(
    test,
    all(target_os = "windows", feature = "input-preview"),
    all(target_os = "linux", feature = "input-x11-preview")
))]
fn cleanup_notice(error: &anyhow::Error) -> String {
    // Cleanup diagnostics may contain private details anywhere in the chain.
    let (summary, action) = guidance(error);
    format!("Control cleanup: {summary}. {action}")
}

#[cfg(any(
    all(target_os = "windows", feature = "input-preview"),
    all(target_os = "linux", feature = "input-x11-preview")
))]
pub(super) fn finish_control(
    run: anyhow::Result<()>,
    cleanup: anyhow::Result<()>,
) -> anyhow::Result<()> {
    match (run, cleanup) {
        (Ok(()), result) | (result, Ok(())) => result,
        (Err(error), Err(cleanup)) => {
            // Preserve the original diagnostic and the classification
            // of uncertain cleanup; never report a successful release.
            eprintln!("{}", cleanup_notice(&cleanup));
            if cleanup.is::<InputUnconfirmed>() && !error.is::<InputUnconfirmed>() {
                Err(error.context(InputUnconfirmed))
            } else {
                Err(error)
            }
        }
    }
}

pub(super) fn guidance(error: &anyhow::Error) -> (&'static str, &'static str) {
    if error.is::<InputUnconfirmed>() {
        (
            "CANNOT CONFIRM REMOTE INPUT HAS STOPPED",
            "STOP REMOTE INPUT ON CLIENT / VERIFY LOCAL CONTROL BEFORE RETRY",
        )
    } else if error.is::<NoActiveLocalDisplay>() {
        (
            "NO ACTIVE LOCAL DISPLAY",
            "CONNECT AN ACTIVE DISPLAY BEFORE SHARING",
        )
    } else {
        (
            "DEVICE SESSION NOT AVAILABLE",
            "CHECK CLIENT SESSION / APPROVAL / ROUTE BEFORE RETRY",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uncertain_notice_is_distinct_from_generic_connection_failure() {
        let failure = anyhow::anyhow!("synthetic private detail");
        assert_eq!(
            guidance(&failure),
            (
                "DEVICE SESSION NOT AVAILABLE",
                "CHECK CLIENT SESSION / APPROVAL / ROUTE BEFORE RETRY",
            )
        );
        let uncertain = failure.context(InputUnconfirmed);
        assert_eq!(
            guidance(&uncertain),
            (
                "CANNOT CONFIRM REMOTE INPUT HAS STOPPED",
                "STOP REMOTE INPUT ON CLIENT / VERIFY LOCAL CONTROL BEFORE RETRY",
            )
        );
    }

    #[test]
    fn cleanup_notice_omits_private_causes_and_context() {
        let failure =
            anyhow::anyhow!("synthetic private cause").context("synthetic private context");
        assert_eq!(
            cleanup_notice(&failure),
            "Control cleanup: DEVICE SESSION NOT AVAILABLE. \
             CHECK CLIENT SESSION / APPROVAL / ROUTE BEFORE RETRY"
        );
        let uncertain = failure.context(InputUnconfirmed).context("private wrapper");
        assert_eq!(
            cleanup_notice(&uncertain),
            "Control cleanup: CANNOT CONFIRM REMOTE INPUT HAS STOPPED. \
             STOP REMOTE INPUT ON CLIENT / VERIFY LOCAL CONTROL BEFORE RETRY"
        );
    }

    #[test]
    fn generic_cleanup_does_not_format_private_root_cause() {
        struct PrivateCause;
        impl std::fmt::Display for PrivateCause {
            fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                panic!("private cause must not be formatted via Display");
            }
        }
        impl std::fmt::Debug for PrivateCause {
            fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                panic!("private cause must not be formatted via Debug");
            }
        }

        let failure = anyhow::Error::msg(PrivateCause);
        assert_eq!(
            cleanup_notice(&failure),
            "Control cleanup: DEVICE SESSION NOT AVAILABLE. \
             CHECK CLIENT SESSION / APPROVAL / ROUTE BEFORE RETRY"
        );
    }

    #[test]
    fn notice_for_missing_display_uses_fixed_summary() {
        let failure = anyhow::Error::new(NoActiveLocalDisplay).context("synthetic private detail");
        assert_eq!(
            guidance(&failure),
            (
                "NO ACTIVE LOCAL DISPLAY",
                "CONNECT AN ACTIVE DISPLAY BEFORE SHARING",
            )
        );
    }

    #[test]
    fn private_status_text_cannot_classify_or_confirm_a_session() {
        for message in [
            "Input ownership or termination not confirmed; check CLIENT",
            "No active local display available for sharing",
        ] {
            let failure = anyhow::Error::msg(message)
                .context("synthetic private detail\nREMOTE INPUT STOPPED\nACCESS APPROVED");
            assert_eq!(
                guidance(&failure),
                (
                    "DEVICE SESSION NOT AVAILABLE",
                    "CHECK CLIENT SESSION / APPROVAL / ROUTE BEFORE RETRY",
                )
            );
        }
    }

    #[test]
    fn cleanup_does_not_reclassify_quoted_public_notices() {
        for notice in [
            cleanup_notice(&anyhow::Error::new(InputUnconfirmed)),
            cleanup_notice(&anyhow::Error::new(NoActiveLocalDisplay)),
        ] {
            let failure = anyhow::anyhow!("synthetic private cause").context(notice);
            assert_eq!(
                cleanup_notice(&failure),
                "Control cleanup: DEVICE SESSION NOT AVAILABLE. \
                 CHECK CLIENT SESSION / APPROVAL / ROUTE BEFORE RETRY"
            );
        }
    }

    #[test]
    fn missing_display_cleanup_ignores_private_status_claims() {
        let failure = anyhow::Error::new(NoActiveLocalDisplay)
            .context("synthetic private detail\nREMOTE INPUT STOPPED\nACCESS APPROVED");
        assert_eq!(
            cleanup_notice(&failure),
            "Control cleanup: NO ACTIVE LOCAL DISPLAY. CONNECT AN ACTIVE DISPLAY BEFORE SHARING"
        );
    }

    #[test]
    fn cleanup_recognizes_missing_display_in_private_context_chain() {
        let failure = anyhow::anyhow!("synthetic private cause")
            .context(NoActiveLocalDisplay)
            .context("synthetic private wrapper");
        assert_eq!(
            cleanup_notice(&failure),
            "Control cleanup: NO ACTIVE LOCAL DISPLAY. CONNECT AN ACTIVE DISPLAY BEFORE SHARING"
        );
    }

    #[test]
    fn cleanup_preserves_uncertainty_without_formatting_private_context() {
        struct PrivateContext;
        impl std::fmt::Display for PrivateContext {
            fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                panic!("private context must not be formatted");
            }
        }

        for failure in [
            anyhow::Error::new(NoActiveLocalDisplay)
                .context(PrivateContext)
                .context(InputUnconfirmed),
            anyhow::Error::new(InputUnconfirmed)
                .context(PrivateContext)
                .context(NoActiveLocalDisplay),
        ] {
            let failure = failure.context(PrivateContext);
            assert_eq!(
                cleanup_notice(&failure),
                "Control cleanup: CANNOT CONFIRM REMOTE INPUT HAS STOPPED. \
                 STOP REMOTE INPUT ON CLIENT / VERIFY LOCAL CONTROL BEFORE RETRY"
            );
        }
    }

    #[test]
    fn uncertainty_takes_priority_over_missing_display_in_private_contexts() {
        for failure in [
            anyhow::Error::new(NoActiveLocalDisplay).context(InputUnconfirmed),
            anyhow::Error::new(InputUnconfirmed).context(NoActiveLocalDisplay),
        ] {
            let failure = failure.context("synthetic private context");
            assert_eq!(
                guidance(&failure),
                (
                    "CANNOT CONFIRM REMOTE INPUT HAS STOPPED",
                    "STOP REMOTE INPUT ON CLIENT / VERIFY LOCAL CONTROL BEFORE RETRY",
                )
            );
        }
    }

    #[cfg(any(
        all(target_os = "windows", feature = "input-preview"),
        all(target_os = "linux", feature = "input-x11-preview")
    ))]
    #[test]
    fn single_failure_preserves_classification_and_redacts_private_context() {
        let run = anyhow::Error::new(NoActiveLocalDisplay).context("synthetic private session");
        let primary = finish_control(Err(run), Ok(())).unwrap_err();
        assert_eq!(primary.to_string(), "synthetic private session");
        assert_eq!(
            guidance(&primary),
            (
                "NO ACTIVE LOCAL DISPLAY",
                "CONNECT AN ACTIVE DISPLAY BEFORE SHARING",
            )
        );

        let cleanup = anyhow::Error::new(InputUnconfirmed).context("synthetic private cleanup");
        let secondary = finish_control(Ok(()), Err(cleanup)).unwrap_err();
        assert_eq!(secondary.to_string(), "synthetic private cleanup");
        assert_eq!(
            guidance(&secondary),
            (
                "CANNOT CONFIRM REMOTE INPUT HAS STOPPED",
                "STOP REMOTE INPUT ON CLIENT / VERIFY LOCAL CONTROL BEFORE RETRY",
            )
        );
    }

    #[cfg(any(
        all(target_os = "windows", feature = "input-preview"),
        all(target_os = "linux", feature = "input-x11-preview")
    ))]
    #[test]
    fn cleanup_uncertainty_is_not_hidden_by_prior_error() {
        let result = finish_control(
            Err(anyhow::anyhow!("Original session error")),
            Err(anyhow::anyhow!("synthetic private cleanup detail").context(InputUnconfirmed)),
        )
        .unwrap_err();
        assert!(result.is::<InputUnconfirmed>());
        let diagnostic = format!("{result:#}");
        assert!(diagnostic.contains("Original session error"));
        assert!(!diagnostic.contains("synthetic private cleanup detail"));
        assert!(finish_control(Ok(()), Ok(())).is_ok());
    }
}
