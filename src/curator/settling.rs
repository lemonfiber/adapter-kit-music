//! Waiting until Lidarr has read what it is reading about an artist: one removed while it is
//! still read about is put back by the reading.

use std::time::Duration;

use lemonfiber_ports::service::Failure;

use super::Curator;
use crate::wire::Command;

/// Where Lidarr lists the work it was given.
const COMMANDS: &str = "/command";

/// What that work is called where it cannot be read.
const THE_WORK: &str = "the work it was given";

/// How often Lidarr's work is looked at before a removal is refused.
const LOOKS: usize = 10;

/// How long one look waits for the next.
const BETWEEN_LOOKS: Duration = Duration::from_millis(500);

/// Said where Lidarr is still reading at the last look.
const STILL_READING: &str =
    "it is still reading about this artist, so nothing was removed; try again in a moment";

/// Wait until Lidarr reads neither about the artist `artist` names nor about any of
/// `albums`, each by Lidarr's own id.
pub(super) async fn settled(
    curator: &Curator,
    artist: Option<i64>,
    albums: &[i64],
) -> Result<(), Failure> {
    for look in 1..=LOOKS {
        let work: Vec<Command> = curator.servarr.read(COMMANDS, THE_WORK).await?;
        if !work.iter().any(|one| one.reads(artist, albums)) {
            return Ok(());
        }
        if look < LOOKS {
            tokio::time::sleep(BETWEEN_LOOKS).await;
        }
    }
    Err(curator.refused(STILL_READING))
}

#[cfg(test)]
mod tests;
