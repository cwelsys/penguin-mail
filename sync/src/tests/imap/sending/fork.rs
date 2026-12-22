//! The fork's own tests, apart from upstream's so the two merge.

use super::*;

/// A reply to Ann's message, naming it in `In-Reply-To`.
fn reply_to(id: &str) -> Vec<u8> {
    format!(
        "From: me@example.com\r\nTo: ann@example.com\r\nSubject: Re: Kites\r\n\
         Message-ID: <re-{id}@example.com>\r\nIn-Reply-To: <{id}@example.com>\r\n\r\nSunday.\r\n"
    )
    .into_bytes()
}

/// A forward of Ann's message, naming it in the app's private header.
fn forward_of(id: &str) -> Vec<u8> {
    format!(
        "From: me@example.com\r\nTo: bo@example.com\r\nSubject: Fwd: Kites\r\n\
         Message-ID: <fwd-{id}@example.com>\r\nX-Penguin-Mail-Forwarded: <{id}@example.com>\r\n\r\n\
         See below.\r\n"
    )
    .into_bytes()
}

fn flagged(h: &ImapHarness, mailbox: &str, uid: u32, flag: &str) -> bool {
    h.imap
        .message(mailbox, uid)
        .unwrap()
        .flags
        .iter()
        .any(|f| f.eq_ignore_ascii_case(flag))
}

fn answered(h: &ImapHarness, mailbox: &str, uid: u32) -> bool {
    flagged(h, mailbox, uid, "\\Answered")
}

#[tokio::test]
async fn sending_a_reply_marks_every_copy_of_the_original_answered() {
    let h = imap_harness().await;
    h.imap
        .deliver_flagged("INBOX", &message("a", "Kites", ""), &[], days_ago(1));
    h.imap
        .deliver_flagged("Archive", &message("a", "Kites", ""), &[], days_ago(1));
    h.imap
        .deliver_flagged("INBOX", &message("b", "Plans", ""), &[], days_ago(1));
    h.bootstrap().await;

    h.sync.send(reply_to("a"), None, None).await.unwrap();

    assert!(answered(&h, "INBOX", 1));
    assert!(answered(&h, "Archive", 1));
    assert!(!answered(&h, "INBOX", 2), "a message not replied to stays");
}

#[tokio::test]
async fn a_send_that_answers_nothing_marks_nothing() {
    let h = imap_harness().await;
    h.imap
        .deliver_flagged("INBOX", &message("a", "Kites", ""), &[], days_ago(1));
    h.bootstrap().await;
    let before = h.imap.calls_to("store");

    h.sync.send(outgoing(), None, None).await.unwrap();

    assert!(!answered(&h, "INBOX", 1));
    assert_eq!(h.imap.calls_to("store"), before, "no flag write at all");
}

#[tokio::test]
async fn sending_a_draft_that_replies_marks_the_original_answered() {
    let settings = ImapSettings {
        files_sent_mail: true,
        ..fake_settings()
    };
    let h = imap_harness_on(FakeImap::new(), settings).await;
    h.imap
        .deliver_flagged("INBOX", &message("a", "Kites", ""), &[], days_ago(1));
    h.bootstrap().await;
    let saved = h.sync.save_draft(reply_to("a"), None, None).await.unwrap();

    h.sync.send_draft(&saved.draft_id).await.unwrap();

    assert!(answered(&h, "INBOX", 1));
}

#[tokio::test]
async fn a_reply_draft_found_in_sent_on_a_retry_marks_the_original_answered() {
    let settings = ImapSettings {
        files_sent_mail: true,
        ..fake_settings()
    };
    let h = imap_harness_on(FakeImap::new(), settings).await;
    h.imap
        .deliver_flagged("INBOX", &message("a", "Kites", ""), &[], days_ago(1));
    h.bootstrap().await;
    let saved = h.sync.save_draft(reply_to("a"), None, None).await.unwrap();
    h.smtp
        .fail_next(ImapError::Network("the answer was lost".into()));
    h.sync.send_draft(&saved.draft_id).await.unwrap_err();
    assert!(!answered(&h, "INBOX", 1), "nothing says it went out yet");
    h.imap
        .deliver_flagged("Sent", &reply_to("a"), &["\\Seen"], days_ago(0));

    let sent = h.sync.send_draft(&saved.draft_id).await.unwrap();

    assert_eq!(sent, crate::DraftSent::AlreadySent);
    assert!(answered(&h, "INBOX", 1));
}

#[tokio::test]
async fn an_outbox_message_found_in_sent_on_a_retry_marks_its_original() {
    use std::collections::HashMap;

    use mailrs_store::outbox::{self, Queued};

    use crate::tests::Connected;
    use crate::{Outbox, now_millis};

    let h = imap_harness().await;
    h.imap
        .deliver_flagged("INBOX", &message("a", "Kites", ""), &[], days_ago(1));
    h.imap
        .deliver_flagged("INBOX", &message("b", "Plans", ""), &[], days_ago(1));
    h.bootstrap().await;
    let outbox = Outbox::new(
        Arc::new(Connected(HashMap::from([(
            h.account_id,
            Arc::clone(&h.sync),
        )]))),
        h.db.clone(),
    );
    let at = now_millis();
    for raw in [reply_to("a"), forward_of("b")] {
        h.imap
            .deliver_flagged("Sent", &raw, &["\\Seen"], days_ago(0));
        let tried = Queued {
            account_id: h.account_id,
            send_at: at,
            raw: Some(raw),
            composer: "{}".into(),
            attempts: 1,
            ..Queued::default()
        };
        h.db.write(move |c| outbox::put(c, &tried)).await.unwrap();
    }

    let drained = outbox.send_due(at + 1).await.unwrap();

    assert_eq!(drained.sent.len(), 2, "{drained:?}");
    assert!(h.smtp.sent().is_empty(), "the retry sent nothing");
    assert!(answered(&h, "INBOX", 1));
    assert!(flagged(&h, "INBOX", 2, "$forwarded"));
}

#[tokio::test]
async fn sending_a_forward_marks_the_original_forwarded_and_keeps_the_header_to_itself() {
    let h = imap_harness().await;
    h.imap
        .deliver_flagged("INBOX", &message("a", "Kites", ""), &[], days_ago(1));
    h.bootstrap().await;

    h.sync.send(forward_of("a"), None, None).await.unwrap();

    assert!(flagged(&h, "INBOX", 1, "$forwarded"));
    let submitted = h.smtp.sent();
    assert_eq!(submitted.len(), 1);
    assert!(
        !String::from_utf8_lossy(&submitted[0].raw).contains("X-Penguin-Mail-Forwarded"),
        "no recipient sees the app's own header"
    );
    let copy = h.imap.body("Sent", 1, "").await.unwrap().unwrap();
    assert!(
        !String::from_utf8_lossy(&copy).contains("X-Penguin-Mail-Forwarded"),
        "nor does the copy in Sent carry it"
    );
}

#[tokio::test]
async fn a_mailbox_that_keeps_no_keywords_is_not_asked_to_mark_a_forward() {
    let imap = FakeImap::new();
    imap.with(|s| {
        s.mailbox_mut("INBOX").permanent_flags = ["\\Seen", "\\Answered", "\\Flagged", "\\Draft"]
            .map(String::from)
            .to_vec()
    });
    let h = imap_harness_on(imap, fake_settings()).await;
    h.imap
        .deliver_flagged("INBOX", &message("a", "Kites", ""), &[], days_ago(1));
    h.bootstrap().await;
    let before = h.imap.calls_to("store");

    h.sync.send(forward_of("a"), None, None).await.unwrap();

    assert!(!flagged(&h, "INBOX", 1, "$forwarded"));
    assert_eq!(h.imap.calls_to("store"), before, "no flag write at all");
}

#[tokio::test]
async fn a_draft_saved_from_bytes_on_their_way_out_loses_the_forward_header() {
    let h = imap_harness().await;
    h.bootstrap().await;

    h.sync
        .save_draft(forward_of("a"), None, None)
        .await
        .unwrap();

    let draft = h.imap.body("Drafts", 1, "").await.unwrap().unwrap();
    assert!(!String::from_utf8_lossy(&draft).contains("X-Penguin-Mail-Forwarded"));
}
