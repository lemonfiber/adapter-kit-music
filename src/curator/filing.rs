//! Where the files are that removing an album or an artist deletes: each file of the album's
//! tracks, and the artist's whole folder where the artist goes, which Lidarr leaves standing
//! where another artist is filed in it or beneath it.

use std::path::Path;

use lemonfiber_adapter_kit::endpoint::form_encoded;
use lemonfiber_ports::service::Failure;

use super::{removing, Curator, ARTISTS, THE_ARTISTS};
use crate::wire::{Contents, Filed, TrackFile};

/// Where Lidarr lists the files of the tracks it holds.
const TRACK_FILES: &str = "/trackfile";

/// Where Lidarr lists what stands in a folder.
const FOLDER: &str = "/filesystem";

/// What a list of track files is called where it cannot be read.
const THE_FILES: &str = "the files of the tracks";

/// What a folder's contents are called where they cannot be read.
const THE_FOLDER: &str = "what stands in the artist's folder";

/// Said where Lidarr holds the artist and lists them nowhere.
const FILED_NOWHERE: &str = "it does not say which folder the artist is filed in";

/// Said where Lidarr holds files of the artist and reads nothing in their folder.
const UNREAD: &str = "it holds files of the artist and reads nothing in their folder";

/// Where the files are that removing the album `reference` names deletes.
pub(super) async fn album(curator: &Curator, reference: &str) -> Result<Vec<String>, Failure> {
    let Some(one) = removing::held_album(curator, reference).await? else {
        return Ok(Vec::new());
    };
    let mut files = tracks(curator, "albumId", one.id).await?;
    if let Some(by) = removing::leaving_with(curator, &one).await? {
        if let Some(folder) = folder(curator, by).await? {
            files.retain(|file| !Path::new(file).starts_with(&folder));
            files.push(folder);
        }
    }
    Ok(files)
}

/// Where the files are that removing the artist `reference` names deletes.
pub(super) async fn artist(curator: &Curator, reference: &str) -> Result<Vec<String>, Failure> {
    let Some(id) = removing::held_artist(curator, reference).await? else {
        return Ok(Vec::new());
    };
    Ok(folder(curator, id).await?.into_iter().collect())
}

/// The file of each track Lidarr holds of the album or the artist with `id`, as `named`.
async fn tracks(curator: &Curator, named: &str, id: i64) -> Result<Vec<String>, Failure> {
    let files: Vec<TrackFile> = curator
        .servarr
        .read(&format!("{TRACK_FILES}?{named}={id}"), THE_FILES)
        .await?;
    Ok(files.into_iter().map(|one| one.path).collect())
}

/// The folder Lidarr deletes whole with the artist `id`, or nothing where it leaves the
/// folder for another artist filed in it or beneath it, or where nothing stands in it.
async fn folder(curator: &Curator, id: i64) -> Result<Option<String>, Failure> {
    let every: Vec<Filed> = curator.servarr.read(ARTISTS, THE_ARTISTS).await?;
    let own = every
        .iter()
        .find(|one| one.id == id)
        .map(|one| one.path.trim_end_matches('/'))
        .filter(|path| !path.is_empty())
        .ok_or_else(|| curator.refused(FILED_NOWHERE))?;
    if every
        .iter()
        .any(|other| other.id != id && Path::new(&other.path).starts_with(own))
    {
        return Ok(None);
    }
    let within = format!("{own}/");
    let query = form_encoded(&[("path", within.as_str()), ("includeFiles", "true")]);
    let stands: Contents = curator
        .servarr
        .read(&format!("{FOLDER}?{query}"), THE_FOLDER)
        .await?;
    if !stands.empty() {
        return Ok(Some(own.to_owned()));
    }
    if tracks(curator, "artistId", id).await?.is_empty() {
        Ok(None)
    } else {
        Err(curator.refused(UNREAD))
    }
}

#[cfg(test)]
mod tests;
