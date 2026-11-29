//! Preserve local CLIENT failures across independent lane cleanup.
use anyhow::{Context, Result, ensure};
use tokio::task::JoinError;

/// Both operations have already been awaited. Keep both diagnostics when
/// neither the primary operation nor cleanup succeeded.
pub(super) fn combine(primary: Result<()>, cleanup: Result<()>) -> Result<()> {
    match (primary, cleanup) {
        (Ok(()), result) | (result, Ok(())) => result,
        (Err(primary), Err(cleanup)) => {
            Err(primary.context(format!("Additional CLIENT failure: {cleanup:#}")))
        }
    }
}

/// A locally requested task abort is ordinary termination. An already
/// completed task error or panic is not erased by a subsequent stop.
pub(super) fn finish_input(
    joined: std::result::Result<Result<u32>, JoinError>,
    cancel_requested: bool,
    release: Result<()>,
    failed: bool,
) -> Result<()> {
    let network = match joined {
        Ok(result) => result.map(|_| ()),
        Err(error) if cancel_requested && error.is_cancelled() => Ok(()),
        Err(error) => Err(error).context("CLIENT input worker failed"),
    };
    let outcome = combine(release.context("Release local CLIENT input"), network);
    outcome?;
    ensure!(!failed, "Input stopped after local rejection");
    Ok(())
}

/// A reaped failure is terminal evidence, not an empty successful lane.
/// The detailed failure was already reported when the lane was reaped.
pub(super) fn finish_lanes(
    input: Result<()>,
    screen: Result<()>,
    prior_input_failed: bool,
    prior_screen_failed: bool,
) -> Result<()> {
    let input = input.and_then(|()| {
        ensure!(!prior_input_failed, "CLIENT input lane failed earlier");
        Ok(())
    });
    let screen = screen.and_then(|()| {
        ensure!(!prior_screen_failed, "CLIENT screen lane failed earlier");
        Ok(())
    });
    combine(input, screen)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn completed_input_error_survives_later_stop() {
        let task = tokio::spawn(async { anyhow::bail!("Authenticated input failed") });
        let joined = task.await;
        let error = finish_input(joined, true, Ok(()), false).unwrap_err();
        assert!(format!("{error:#}").contains("Authenticated input failed"));
    }

    #[tokio::test]
    async fn only_requested_abort_is_an_ordinary_stop() {
        for requested in [false, true] {
            let task = tokio::spawn(std::future::pending::<Result<u32>>());
            task.abort();
            assert_eq!(
                finish_input(task.await, requested, Ok(()), false).is_ok(),
                requested
            );
        }
        let task = tokio::spawn(async { panic!("Input worker panic") });
        assert!(finish_input(task.await, true, Ok(()), false).is_err());
        assert!(finish_input(Ok(Ok(1)), true, Ok(()), true).is_err());
    }

    #[test]
    fn independent_failures_survive_reaping_and_cleanup() {
        assert!(finish_lanes(Ok(()), Ok(()), false, false).is_ok());
        let reaped = finish_lanes(Ok(()), Ok(()), true, true).unwrap_err();
        let message = format!("{reaped:#}");
        assert!(message.contains("input lane failed earlier"));
        assert!(message.contains("screen lane failed earlier"));
        let release = Err(anyhow::anyhow!("Native release failed"));
        let network = Ok(Err(anyhow::anyhow!("Network failed")));
        let error = finish_input(network, true, release, false).unwrap_err();
        let message = format!("{error:#}");
        assert!(message.contains("Native release failed"));
        assert!(message.contains("Network failed"));
        let both = combine(Err(anyhow::anyhow!("Session failed")), Err(error)).unwrap_err();
        let message = format!("{both:#}");
        assert!(message.contains("Session failed"));
        assert!(message.contains("Native release failed"));
        assert!(message.contains("Network failed"));
    }
}
