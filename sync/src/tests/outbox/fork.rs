//! The fork's own tests, apart from upstream's so the two merge.

use super::*;

#[tokio::test]
async fn a_reply_finds_the_message_it_answers_by_its_message_id() {
    let h = harness().await;
    let account_id = h.account_id;
    let upsert = Change::Upsert {
        meta: Box::new(mailrs_domain::MessageMeta {
            rfc822_msgid: Some("<plans@example.com>".into()),
            ..meta("m1", "t1", 1, &[labels::INBOX])
        }),
        generation: 1,
    };
    h.db.write(move |c| messages::apply(c, account_id, &[upsert]).map(drop))
        .await
        .unwrap();
    let found = h.sync.answered("<plans@example.com>").await.unwrap();
    assert_eq!(
        found.map(|(m, reply_to)| (m.id, reply_to)),
        Some(("m1".to_string(), vec![]))
    );
    let desk = mailrs_domain::Address {
        name: None,
        email: "desk@example.com".into(),
    };
    let body = mailrs_domain::MessageBody {
        provenance: mailrs_domain::Provenance {
            reply_to: Some(vec![desk.clone()]),
            ..Default::default()
        },
        ..Default::default()
    };
    h.db.write(move |c| mailrs_store::bodies::put_body(c, account_id, "m1", &body, 1))
        .await
        .unwrap();
    let found = h.sync.answered("<plans@example.com>").await.unwrap();
    assert_eq!(found.map(|(_, reply_to)| reply_to), Some(vec![desk]));
    assert!(
        h.sync
            .answered("<other@example.com>")
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn an_account_gmail_names_no_sender_for_takes_the_name_on_its_sent_mail() {
    let h = harness().await;
    h.bootstrap_all().await;
    let email = h.fake.with(|s| {
        s.display_name = None;
        s.email.clone()
    });
    let named = |id: &str, name: Option<&str>, from: &str, date, labels: &[&str]| {
        let mut m = meta(id, id, date, labels);
        m.from = Some(mailrs_domain::Address {
            name: name.map(str::to_string),
            email: from.into(),
        });
        m
    };
    let now = crate::now_millis();
    h.fake.deliver(named(
        "old",
        Some("Old Name"),
        &email,
        now - 3000,
        &["SENT"],
    ));
    h.fake.deliver(named(
        "mine",
        Some("Dana Reis"),
        &email.to_uppercase(),
        now - 2000,
        &["SENT"],
    ));
    h.fake
        .deliver(named("bare", None, &email, now - 1000, &["SENT"]));
    h.fake
        .deliver(named("spoof", Some("Not Me"), &email, now, &["INBOX"]));
    h.sync.incremental().await.unwrap();
    assert_eq!(
        settings(&h)
            .display_name(h.account_id)
            .await
            .unwrap()
            .as_deref(),
        Some("Dana Reis")
    );
}

#[tokio::test]
async fn a_reply_marks_nothing_on_gmail_which_keeps_no_answered_state() {
    let h = harness().await;
    h.fake.deliver(meta("a", "t1", 100, &["INBOX"]));
    h.bootstrap_all().await;
    let before = h.fake.usage();
    let reply = b"From: me@example.com\r\nTo: a@example.com\r\nSubject: Re\r\n\
Message-ID: <re-a@example.com>\r\nIn-Reply-To: <a@example.com>\r\n\r\nYes.\r\n";

    h.sync.send(reply.to_vec(), None, None).await.unwrap();

    let after = h.fake.usage();
    for method in ["users.messages.modify", "users.messages.batchModify"] {
        assert_eq!(after.calls_to(method), before.calls_to(method));
    }
}
