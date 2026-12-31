use std::sync::Arc;

use lemonfiber_fixtures::http::Fake;
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{MusicCurating, MusicUnit};

use crate::curator::tests::{curator, ok, refused};

const ABBEY_ROAD: &str = "9162580e-5df4-32de-80cc-f45a8d8a9b1d";

const BEATLES: &str = "b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d";

const THE_ALBUM: &str = r#"[{"id":7,"foreignAlbumId":"9162580e-5df4-32de-80cc-f45a8d8a9b1d","artistId":4,"monitored":true}]"#;

const THE_ARTIST: &str = r#"[{"id":4,"foreignArtistId":"b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d","artistName":"The Beatles"}]"#;

const ALONE: &str = r#"[{"id":7,"monitored":true}]"#;

const NOT_ALONE: &str = r#"[{"id":7,"monitored":true},{"id":8,"monitored":true}]"#;

const FILED: &str = r#"[{"id":4,"path":"/data/media/music/The Beatles/"},
    {"id":5,"path":"/data/media/music/The Beatles Revival"}]"#;

const TRACKS: &str = r#"[{"path":"/data/media/music/The Beatles/Abbey Road/01.flac"},
    {"path":"/data/media/music/Elsewhere/02.flac"}]"#;

const STANDS: &str =
    r#"{"parent":"/data/media/music/","directories":[{"name":"Abbey Road"}],"files":[]}"#;

const NOTHING_STANDS: &str = r#"{"parent":"/data/media/music/","directories":[],"files":[]}"#;

/// A Lidarr holding Abbey Road, with `theirs` the albums of its artist, `filed` where every
/// artist is, `tracks` the files it holds and `stands` what is in the artist's folder.
fn holding(theirs: &str, filed: &str, tracks: &str, stands: &str) -> Arc<Fake> {
    let get = Some(Method::Get);
    Fake::by_rules(vec![
        (get, "/album?foreignAlbumId=", ok(THE_ALBUM)),
        (get, "/album?artistId=4", ok(theirs)),
        (get, "/artist?mbId=", ok(THE_ARTIST)),
        (get, "/artist", ok(filed)),
        (get, "/trackfile?", ok(tracks)),
        (get, "/filesystem?", ok(stands)),
    ])
}

fn only_read(fake: &Fake) -> bool {
    fake.requests().iter().all(|one| one.method == Method::Get)
}

#[tokio::test]
async fn an_album_whose_artist_stays_is_the_files_of_its_tracks() {
    let fake = holding(NOT_ALONE, FILED, TRACKS, STANDS);

    let files = curator(&fake).files(MusicUnit::Album, ABBEY_ROAD).await;

    assert_eq!(
        files.ok(),
        Some(vec![
            "/data/media/music/The Beatles/Abbey Road/01.flac".to_owned(),
            "/data/media/music/Elsewhere/02.flac".to_owned(),
        ])
    );
    assert!(fake.asked_for("/trackfile?albumId=7"));
    assert!(!fake.asked_for("/filesystem"));
    assert!(only_read(&fake));
}

#[tokio::test]
async fn an_album_taking_its_artist_along_is_their_whole_folder_and_what_is_filed_elsewhere() {
    let fake = holding(ALONE, FILED, TRACKS, STANDS);

    let files = curator(&fake).files(MusicUnit::Album, ABBEY_ROAD).await;

    assert_eq!(
        files.ok(),
        Some(vec![
            "/data/media/music/Elsewhere/02.flac".to_owned(),
            "/data/media/music/The Beatles".to_owned(),
        ])
    );
    assert!(fake
        .asked_for("/filesystem?path=%2Fdata%2Fmedia%2Fmusic%2FThe+Beatles%2F&includeFiles=true"));
    assert!(only_read(&fake));
}

#[tokio::test]
async fn an_artist_is_their_whole_folder() {
    let fake = holding(ALONE, FILED, TRACKS, STANDS);

    let files = curator(&fake).files(MusicUnit::Artist, BEATLES).await;

    assert_eq!(
        files.ok(),
        Some(vec!["/data/media/music/The Beatles".to_owned()])
    );
    assert!(only_read(&fake));
}

#[tokio::test]
async fn a_folder_another_artist_is_filed_in_or_beneath_stays() {
    for other in [
        "/data/media/music/The Beatles",
        "/data/media/music/The Beatles/Wings",
    ] {
        let filed = format!(
            r#"[{{"id":4,"path":"/data/media/music/The Beatles"}},{{"id":5,"path":"{other}"}}]"#
        );
        let fake = holding(ALONE, &filed, TRACKS, STANDS);
        let lidarr = curator(&fake);

        assert_eq!(
            lidarr.files(MusicUnit::Artist, BEATLES).await.ok(),
            Some(Vec::new()),
            "{other}"
        );
        assert_eq!(
            lidarr
                .files(MusicUnit::Album, ABBEY_ROAD)
                .await
                .ok()
                .map(|files| files.len()),
            Some(2),
            "{other}"
        );
    }
}

#[tokio::test]
async fn an_artist_nothing_is_held_of_has_no_file() {
    let fake = holding(ALONE, FILED, "[]", NOTHING_STANDS);
    let lidarr = curator(&fake);

    for (unit, reference) in [(MusicUnit::Artist, BEATLES), (MusicUnit::Album, ABBEY_ROAD)] {
        assert_eq!(
            lidarr.files(unit, reference).await.ok(),
            Some(Vec::new()),
            "{unit:?}"
        );
    }
    assert!(fake.asked_for("/trackfile?artistId=4"));
}

#[tokio::test]
async fn a_folder_lidarr_reads_nothing_in_while_it_holds_files_of_the_artist_is_not_known() {
    let fake = holding(ALONE, FILED, TRACKS, NOTHING_STANDS);

    let files = curator(&fake).files(MusicUnit::Artist, BEATLES).await;

    assert_eq!(
        refused(files.err()),
        "it holds files of the artist and reads nothing in their folder"
    );
}

#[tokio::test]
async fn an_artist_lidarr_files_nowhere_is_not_known() {
    for filed in ["[]", r#"[{"id":4,"path":""}]"#] {
        let fake = holding(ALONE, filed, TRACKS, STANDS);

        let files = curator(&fake).files(MusicUnit::Artist, BEATLES).await;

        assert_eq!(
            refused(files.err()),
            "it does not say which folder the artist is filed in",
            "{filed}"
        );
    }
}

#[tokio::test]
async fn what_lidarr_does_not_hold_has_no_file() {
    let fake = Fake::always(ok("[]"));
    let lidarr = curator(&fake);

    for (unit, reference) in [
        (MusicUnit::Album, ABBEY_ROAD),
        (MusicUnit::Artist, BEATLES),
        (MusicUnit::Album, "conformance"),
        (MusicUnit::Artist, "conformance"),
    ] {
        assert_eq!(
            lidarr.files(unit, reference).await.ok(),
            Some(Vec::new()),
            "{unit:?} {reference}"
        );
    }
    assert_eq!(fake.requests().len(), 2);
}
