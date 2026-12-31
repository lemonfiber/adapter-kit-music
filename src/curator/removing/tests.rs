use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{MusicCurating, MusicUnit};

use crate::curator::tests::{curator, ok, refused};

const ABBEY_ROAD: &str = "9162580e-5df4-32de-80cc-f45a8d8a9b1d";

const BEATLES: &str = "b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d";

const THE_ALBUM: &str = "/album?foreignAlbumId=9162580e-5df4-32de-80cc-f45a8d8a9b1d";

const THEIR_ALBUMS: &str = "/album?artistId=4";

fn removals(fake: &Fake) -> Vec<String> {
    fake.requests()
        .into_iter()
        .filter(|one| one.method == Method::Delete)
        .map(|one| one.url)
        .collect()
}

const WORK: &str = "/command";

const NO_WORK: &str = "[]";

const HELD_ALBUM: &str = r#"[{"id":7,"foreignAlbumId":"9162580e-5df4-32de-80cc-f45a8d8a9b1d","artistId":4,"monitored":true}]"#;

const HELD_ARTIST: &str = r#"[{"id":4,"foreignArtistId":"b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d","artistName":"The Beatles"}]"#;

const READING_OF_THEM: &str =
    r#"[{"name":"RefreshArtist","status":"started","body":{"artistIds":[4]}}]"#;

const READING_OF_THEIR_ALBUM: &str =
    r#"[{"name":"RefreshAlbum","status":"queued","body":{"albumId":8}}]"#;

const STILL_READING: &str =
    "it is still reading about this artist, so nothing was removed; try again in a moment";

fn holding(work: Vec<Answer>, albums: Vec<Answer>, theirs: &str) -> Arc<Fake> {
    Fake::by_route_in_turn(vec![
        (Method::Get, WORK, work),
        (Method::Get, THE_ALBUM, albums),
        (Method::Get, THEIR_ALBUMS, vec![ok(theirs)]),
        (Method::Delete, "/album/7?", vec![ok("")]),
        (Method::Delete, "/artist/4?", vec![ok("")]),
    ])
}

fn album_with(theirs: &str) -> Arc<Fake> {
    holding(vec![ok(NO_WORK)], vec![ok(HELD_ALBUM), ok("[]")], theirs)
}

fn artist_with(work: Vec<Answer>, artists: Vec<Answer>) -> Arc<Fake> {
    Fake::by_route_in_turn(vec![
        (Method::Get, WORK, work),
        (Method::Get, "/artist?mbId=", artists),
        (
            Method::Get,
            THEIR_ALBUMS,
            vec![ok(r#"[{"id":7},{"id":8}]"#)],
        ),
        (Method::Delete, "/artist/4?", vec![ok("")]),
    ])
}

fn looks_at_the_work(fake: &Fake) -> usize {
    fake.requests()
        .iter()
        .filter(|one| one.url.ends_with(WORK))
        .count()
}

#[tokio::test]
async fn an_album_is_removed_alone_with_its_files_where_its_artist_holds_more() {
    for theirs in [
        r#"[{"id":7,"monitored":true},{"id":8,"monitored":true}]"#,
        r#"[{"id":7,"monitored":true},{"id":8,"statistics":{"trackFileCount":3,"totalTrackCount":12}}]"#,
    ] {
        let fake = album_with(theirs);

        let removed = curator(&fake).remove(MusicUnit::Album, ABBEY_ROAD).await;

        assert!(removed.is_ok(), "{removed:?}");
        assert_eq!(
            removals(&fake),
            ["http://lidarr:8686/api/v1/album/7?deleteFiles=true&addImportListExclusion=false"],
            "{theirs}"
        );
    }
}

#[tokio::test]
async fn an_album_takes_its_artist_with_it_where_nothing_else_of_theirs_is_held() {
    let fake = album_with(
        r#"[{"id":7,"monitored":true},{"id":8,"monitored":false},
            {"id":9,"statistics":{"trackFileCount":0,"totalTrackCount":12}}]"#,
    );

    let removed = curator(&fake).remove(MusicUnit::Album, ABBEY_ROAD).await;

    assert!(removed.is_ok(), "{removed:?}");
    assert_eq!(
        removals(&fake),
        [
            "http://lidarr:8686/api/v1/album/7?deleteFiles=true&addImportListExclusion=false",
            "http://lidarr:8686/api/v1/artist/4?deleteFiles=true&addImportListExclusion=false"
        ]
    );
}

#[tokio::test]
async fn an_album_naming_no_artist_is_removed_alone() {
    let fake = holding(
        vec![ok(NO_WORK)],
        vec![
            ok(r#"[{"id":7,"foreignAlbumId":"9162580e-5df4-32de-80cc-f45a8d8a9b1d"}]"#),
            ok("[]"),
        ],
        "[]",
    );

    let removed = curator(&fake).remove(MusicUnit::Album, ABBEY_ROAD).await;

    assert!(removed.is_ok(), "{removed:?}");
    assert_eq!(removals(&fake).len(), 1);
    assert!(!fake.asked_for("artistId"));
}

#[tokio::test]
async fn an_album_lidarr_does_not_hold_exactly_is_refused_and_nothing_is_removed() {
    for found in [
        "[]",
        r#"[{"id":7,"foreignAlbumId":"9162580e-5df4-32de-80cc-f45a8d8a9b1d"},
            {"id":8,"foreignAlbumId":"9162580e-5df4-32de-80cc-f45a8d8a9b1d"}]"#,
        r#"[{"id":7,"foreignAlbumId":"1b022e01-4da6-387b-8658-8678046e4cef"}]"#,
        r#"[{"id":7}]"#,
    ] {
        let fake = Fake::by_rules(vec![
            (Some(Method::Get), THE_ALBUM, ok(found)),
            (None, "/", ok("")),
        ]);

        let removed = curator(&fake).remove(MusicUnit::Album, ABBEY_ROAD).await;

        assert_eq!(refused(removed.err()), "it holds no such album", "{found}");
        assert!(removals(&fake).is_empty(), "{found}");
        assert!(!fake.asked_for("artistId"), "{found}");
    }
}

#[tokio::test]
async fn an_album_reference_that_is_no_musicbrainz_id_is_refused_unasked() {
    let fake = Fake::always(ok("[]"));

    let removed = curator(&fake).remove(MusicUnit::Album, "conformance").await;

    assert_eq!(refused(removed.err()), "it holds no such album");
    assert!(fake.requests().is_empty());
}

#[tokio::test]
async fn an_album_lidarr_will_not_remove_keeps_its_artist() {
    let fake = Fake::by_rules(vec![
        (Some(Method::Get), WORK, ok(NO_WORK)),
        (Some(Method::Get), THE_ALBUM, ok(HELD_ALBUM)),
        (Some(Method::Get), THEIR_ALBUMS, ok(r#"[{"id":7}]"#)),
        (Some(Method::Delete), "/album/7?", Answer::reply(500, "")),
    ]);

    let removed = curator(&fake).remove(MusicUnit::Album, ABBEY_ROAD).await;

    assert!(removed.is_err());
    assert_eq!(removals(&fake).len(), 1);
}

#[tokio::test]
async fn an_artist_is_removed_with_every_album_and_its_files() {
    let fake = artist_with(vec![ok(NO_WORK)], vec![ok(HELD_ARTIST), ok("[]")]);

    let removed = curator(&fake).remove(MusicUnit::Artist, BEATLES).await;

    assert!(removed.is_ok(), "{removed:?}");
    assert_eq!(
        removals(&fake),
        ["http://lidarr:8686/api/v1/artist/4?deleteFiles=true&addImportListExclusion=false"]
    );
}

#[tokio::test]
async fn an_artist_lidarr_does_not_hold_exactly_is_refused_and_nothing_is_removed() {
    for found in [
        "[]",
        r#"[{"id":4,"foreignArtistId":"b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d","artistName":"a"},
            {"id":5,"foreignArtistId":"b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d","artistName":"b"}]"#,
        r#"[{"id":4,"foreignArtistId":"83d91898-7763-47d7-b03b-b92132375c47","artistName":"a"}]"#,
        r#"[{"foreignArtistId":"b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d","artistName":"a"}]"#,
    ] {
        let fake = Fake::by_rules(vec![
            (Some(Method::Get), "/artist?mbId=", ok(found)),
            (None, "/", ok("")),
        ]);

        let removed = curator(&fake).remove(MusicUnit::Artist, BEATLES).await;

        assert_eq!(refused(removed.err()), "it holds no such artist", "{found}");
        assert!(removals(&fake).is_empty(), "{found}");
    }
}

#[tokio::test]
async fn an_artist_reference_that_is_no_musicbrainz_id_is_refused_unasked() {
    let fake = Fake::always(ok("[]"));
    let curator = curator(&fake);

    for reference in [
        "conformance",
        "b10bbbfc-cf9e-42e0-be17",
        "b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d-0",
        "b10bbbf-ccf9e-42e0-be17-e2c3e1d2600d",
        "b10bbbfg-cf9e-42e0-be17-e2c3e1d2600d",
    ] {
        let removed = curator.remove(MusicUnit::Artist, reference).await;

        assert_eq!(
            refused(removed.err()),
            "it holds no such artist",
            "{reference}"
        );
    }
    assert!(fake.requests().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_removal_waits_until_lidarr_has_read_about_the_artist() {
    let album = holding(
        vec![ok(READING_OF_THEM), ok(READING_OF_THEM), ok(NO_WORK)],
        vec![ok(HELD_ALBUM), ok("[]")],
        "[]",
    );
    let artist = artist_with(
        vec![ok(READING_OF_THEIR_ALBUM), ok(READING_OF_THEM), ok(NO_WORK)],
        vec![ok(HELD_ARTIST), ok("[]")],
    );

    let of_album = curator(&album).remove(MusicUnit::Album, ABBEY_ROAD).await;
    let of_artist = curator(&artist).remove(MusicUnit::Artist, BEATLES).await;

    assert!(of_album.is_ok(), "{of_album:?}");
    assert!(of_artist.is_ok(), "{of_artist:?}");
    for fake in [&album, &artist] {
        assert_eq!(looks_at_the_work(fake), 3);
        let urls: Vec<String> = fake.requests().into_iter().map(|one| one.url).collect();
        let last_look = urls.iter().rposition(|url| url.ends_with(WORK));
        let first_removal = urls.iter().position(|url| url.contains("deleteFiles"));
        assert!(last_look < first_removal, "{urls:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_removal_is_refused_with_nothing_removed_where_lidarr_reads_on() {
    let album = holding(vec![ok(READING_OF_THEM)], vec![ok(HELD_ALBUM)], "[]");
    let artist = artist_with(vec![ok(READING_OF_THEIR_ALBUM)], vec![ok(HELD_ARTIST)]);

    let of_album = curator(&album).remove(MusicUnit::Album, ABBEY_ROAD).await;
    let of_artist = curator(&artist).remove(MusicUnit::Artist, BEATLES).await;

    assert_eq!(refused(of_album.err()), STILL_READING);
    assert_eq!(refused(of_artist.err()), STILL_READING);
    assert!(removals(&album).is_empty() && removals(&artist).is_empty());
}

#[tokio::test]
async fn what_lidarr_puts_back_is_not_said_to_be_gone() {
    let album = holding(vec![ok(NO_WORK)], vec![ok(HELD_ALBUM)], "[]");
    let artist = artist_with(vec![ok(NO_WORK)], vec![ok(HELD_ARTIST)]);

    let of_album = curator(&album).remove(MusicUnit::Album, ABBEY_ROAD).await;
    let of_artist = curator(&artist).remove(MusicUnit::Artist, BEATLES).await;

    assert_eq!(
        refused(of_album.err()),
        "it put the album back as it was removed; try again in a moment"
    );
    assert_eq!(
        refused(of_artist.err()),
        "it put the artist back as they were removed; try again in a moment"
    );
    assert_eq!(removals(&album).len(), 2);
    assert_eq!(removals(&artist).len(), 1);
}
