//! Removing what Lidarr holds with its files, excluding nothing from a later import: an
//! album alone, with its artist where Lidarr wants nothing else of theirs and the house
//! holds none of it, or an artist with every album. Nothing is removed while Lidarr reads
//! about it, and what Lidarr puts back all the same is not said to be gone.

use lemonfiber_adapter_kit::endpoint::form_encoded;
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::Failure;

use super::{settling, Curator, ALBUMS, ARTISTS, THE_ALBUMS, THE_ARTISTS};
use crate::wire::{Artist, Held};

/// What a removal tells Lidarr: take the files with it and exclude nothing from a later
/// import.
const WITH_ITS_FILES: &str = "deleteFiles=true&addImportListExclusion=false";

/// The lengths of the groups of hexadecimal digits a MusicBrainz id is written in, joined
/// by hyphens.
const MUSICBRAINZ_ID: [usize; 5] = [8, 4, 4, 4, 12];

/// Said where Lidarr holds no album by the reference.
const NO_SUCH_ALBUM: &str = "it holds no such album";

/// Said where Lidarr holds no artist by the reference.
const NO_SUCH_ARTIST: &str = "it holds no such artist";

/// Said where Lidarr holds the album again right after its removal.
const ALBUM_BACK: &str = "it put the album back as it was removed; try again in a moment";

/// Said where Lidarr holds the artist again right after their removal.
const ARTIST_BACK: &str = "it put the artist back as they were removed; try again in a moment";

/// Remove the album `reference` names alone with its files, and its artist with it where
/// Lidarr wants no other album of theirs and the house holds none.
pub(super) async fn album(curator: &Curator, reference: &str) -> Result<(), Failure> {
    let one = held_album(curator, reference)
        .await?
        .ok_or_else(|| curator.refused(NO_SUCH_ALBUM))?;
    settling::settled(curator, one.artist_id, &[one.id]).await?;
    let alone = leaving_with(curator, &one).await?;
    removed(curator, ALBUMS, one.id).await?;
    if let Some(by) = alone {
        removed(curator, ARTISTS, by).await?;
    }
    match held_album(curator, reference).await? {
        Some(_) => Err(curator.refused(ALBUM_BACK)),
        None => Ok(()),
    }
}

/// Remove the artist `reference` names with every album and its files.
pub(super) async fn artist(curator: &Curator, reference: &str) -> Result<(), Failure> {
    let id = held_artist(curator, reference)
        .await?
        .ok_or_else(|| curator.refused(NO_SUCH_ARTIST))?;
    let theirs: Vec<i64> = albums_of(curator, id)
        .await?
        .iter()
        .map(|one| one.id)
        .collect();
    settling::settled(curator, Some(id), &theirs).await?;
    removed(curator, ARTISTS, id).await?;
    match held_artist(curator, reference).await? {
        Some(_) => Err(curator.refused(ARTIST_BACK)),
        None => Ok(()),
    }
}

/// Every album Lidarr lists of the artist with its own id `by`.
async fn albums_of(curator: &Curator, by: i64) -> Result<Vec<Held>, Failure> {
    curator
        .servarr
        .read(&format!("{ALBUMS}?artistId={by}"), THE_ALBUMS)
        .await
}

/// The one album Lidarr holds by `reference`, or nothing where it holds none or several.
pub(super) async fn held_album(
    curator: &Curator,
    reference: &str,
) -> Result<Option<Held>, Failure> {
    if !musicbrainz_id(reference) {
        return Ok(None);
    }
    let query = form_encoded(&[("foreignAlbumId", reference)]);
    let found: Vec<Held> = curator
        .servarr
        .read(&format!("{ALBUMS}?{query}"), THE_ALBUMS)
        .await?;
    Ok(only(found, |one| {
        one.foreign_album_id.as_deref() == Some(reference)
    }))
}

/// Lidarr's id for the one artist it holds by `reference`, or nothing where it holds none or
/// several.
pub(super) async fn held_artist(
    curator: &Curator,
    reference: &str,
) -> Result<Option<i64>, Failure> {
    if !musicbrainz_id(reference) {
        return Ok(None);
    }
    let query = form_encoded(&[("mbId", reference)]);
    let found: Vec<Artist> = curator
        .servarr
        .read(&format!("{ARTISTS}?{query}"), THE_ARTISTS)
        .await?;
    Ok(only(found, |one| one.foreign_artist_id == reference).and_then(|one| one.id))
}

/// Lidarr's id for the artist of the album `one` where they are removed with it: Lidarr
/// wants no other album of theirs and the house holds none.
pub(super) async fn leaving_with(curator: &Curator, one: &Held) -> Result<Option<i64>, Failure> {
    let Some(by) = one.artist_id else {
        return Ok(None);
    };
    let theirs = albums_of(curator, by).await?;
    Ok((!theirs
        .iter()
        .any(|other| other.id != one.id && other.kept()))
    .then_some(by))
}

/// The one of `found`, where it holds exactly one and `named` holds of it.
fn only<T>(found: Vec<T>, named: impl Fn(&T) -> bool) -> Option<T> {
    let mut found = found.into_iter();
    match (found.next(), found.next()) {
        (Some(one), None) if named(&one) => Some(one),
        _ => None,
    }
}

/// The one at `path` with Lidarr's `id` removed with its files.
async fn removed(curator: &Curator, path: &str, id: i64) -> Result<(), Failure> {
    curator
        .servarr
        .done(
            Method::Delete,
            &format!("{path}/{id}?{WITH_ITS_FILES}"),
            None,
        )
        .await
}

/// Whether `reference` is written as a MusicBrainz id, as every reference the kit gives
/// is.
fn musicbrainz_id(reference: &str) -> bool {
    let groups: Vec<&str> = reference.split('-').collect();
    groups.len() == MUSICBRAINZ_ID.len()
        && groups.iter().zip(MUSICBRAINZ_ID).all(|(group, length)| {
            group.len() == length && group.bytes().all(|digit| digit.is_ascii_hexdigit())
        })
}

#[cfg(test)]
mod tests;
