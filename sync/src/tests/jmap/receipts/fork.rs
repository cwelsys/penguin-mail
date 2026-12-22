//! The fork's own tests, apart from upstream's so the two merge.

use super::*;

#[tokio::test]
async fn sending_a_reply_marks_the_original_answered() {
    let h = over(FakeJmap::new()).await;
    let id = asked(&h).await;
    let reply = b"From: me@example.com\r\nTo: ines@allotment.example\r\nSubject: Re: Rota\r\n\
Message-ID: <re-rota@example.com>\r\nIn-Reply-To: <rota@allotment.example>\r\n\r\nSeen it.\r\n";

    h.sync.send(reply.to_vec(), None, None).await.unwrap();

    assert!(
        h.fake
            .with(|s| s.emails[&id].keywords.contains("$answered")),
        "other mail programs show the reply arrow"
    );
}

#[tokio::test]
async fn sending_a_forward_marks_the_original_forwarded() {
    let h = over(FakeJmap::new()).await;
    let id = asked(&h).await;
    let forward = b"From: me@example.com\r\nTo: ada@example.com\r\nSubject: Fwd: Rota\r\n\
Message-ID: <fwd-rota@example.com>\r\nX-Penguin-Mail-Forwarded: <rota@allotment.example>\r\n\r\nSee below.\r\n";

    h.sync.send(forward.to_vec(), None, None).await.unwrap();

    assert!(
        h.fake
            .with(|s| s.emails[&id].keywords.contains("$forwarded")),
        "other mail programs show the forwarded arrow"
    );
    let sent = h.fake.with(|s| s.sent.clone());
    assert_eq!(sent.len(), 1);
    assert!(
        !String::from_utf8_lossy(&sent[0].raw).contains("X-Penguin-Mail-Forwarded"),
        "the server never sees the app's own header"
    );
}
