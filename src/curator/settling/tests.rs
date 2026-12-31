use std::time::Duration;

use lemonfiber_fixtures::http::{Answer, Fake};
use tokio::time::Instant;

use super::settled;
use crate::curator::tests::{curator, ok, refused};

const STILL_READING: &str =
    "it is still reading about this artist, so nothing was removed; try again in a moment";

#[tokio::test(start_paused = true)]
async fn work_that_reads_about_something_else_or_has_ended_is_not_waited_for() {
    for work in [
        "[]",
        r#"[{"name":"RefreshArtist","status":"completed","body":{"artistIds":[4]}}]"#,
        r#"[{"name":"RefreshArtist","status":"started","body":{"artistIds":[5]}}]"#,
        r#"[{"name":"RefreshArtist","status":"started","body":{"artistIds":[]}}]"#,
        r#"[{"name":"RefreshAlbum","status":"started","body":{"albumId":9}}]"#,
        r#"[{"name":"RescanFolders","status":"started","body":{"artistIds":[4]}}]"#,
        r#"[{"name":"RescanFolders","status":"started","body":{"artistIds":null}},{"name":"RefreshArtist","status":"queued"}]"#,
    ] {
        let began = Instant::now();

        let waited = settled(&curator(&Fake::always(ok(work))), Some(4), &[7]).await;

        assert!(waited.is_ok(), "{work}: {waited:?}");
        assert_eq!(began.elapsed(), Duration::ZERO, "{work}");
    }
}

#[tokio::test(start_paused = true)]
async fn unfinished_reading_of_the_artist_or_the_album_is_waited_for_a_few_seconds() {
    for work in [
        r#"[{"name":"RefreshArtist","status":"started","body":{"artistIds":[3,4]}}]"#,
        r#"[{"name":"BulkRefreshArtist","status":"queued","body":{"artistIds":[4]}}]"#,
        r#"[{"name":"RefreshAlbum","status":"queued","body":{"albumId":7}}]"#,
    ] {
        let began = Instant::now();

        let waited = settled(&curator(&Fake::always(ok(work))), Some(4), &[7]).await;

        assert_eq!(refused(waited.err()), STILL_READING, "{work}");
        assert_eq!(began.elapsed(), Duration::from_millis(4500), "{work}");
    }
}

#[tokio::test]
async fn work_that_cannot_be_read_is_not_taken_for_none() {
    let fake = Fake::always(Answer::reply(500, ""));

    let waited = settled(&curator(&fake), Some(4), &[7]).await;

    assert!(waited.is_err());
}
