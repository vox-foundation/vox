//! Integration tests for local `Publisher::publish_all` and `SyndicationHandoffPayloadV1` handoff (`SOCIAL-03`, `SOCIAL-04`).

use chrono::Utc;
use vox_publisher::handoff::build_syndication_handoff_payload;
use vox_publisher::types::{OpenCollectiveConfig, SyndicationConfig, UnifiedNewsItem};
use vox_publisher::{ChannelOutcome, Publisher, PublisherConfig};

#[tokio::test]
async fn twitter_and_opencollective_queue_handoff_to_vox_ops_syndication() {
    let item = UnifiedNewsItem {
        id: "mock-item".to_string(),
        title: "T".to_string(),
        author: "A".to_string(),
        published_at: Utc::now(),
        tags: vec![],
        content_markdown: "body".to_string(),
        syndication: SyndicationConfig {
            social: vec![vox_publisher::types::SocialChannel::Twitter],
            forge: None,
            open_collective: Some(OpenCollectiveConfig {
                is_private: false,
                scheduled_publish_at: None,
            }),
            crates_io: None,
            rss: false,
            dry_run: false,
            ..Default::default()
        },
        topic_pack: None,
    };

    let publisher = Publisher::new(PublisherConfig {
        twitter_bearer_token: Some("bearer".into()),
        open_collective_token: Some("oc-key".into()),
        dry_run: false,
        ..Default::default()
    });

    let out = publisher.publish_all(&item).await.expect("publish");
    assert!(
        matches!(&out.twitter, ChannelOutcome::HandedOff { handoff_id } if handoff_id == "queued:vox-ops-syndication")
    );
    assert!(matches!(
        &out.open_collective,
        ChannelOutcome::HandedOff { .. }
    ));
    // A handoff is not a live publish: callers must not mark the item published.
    assert!(!out.all_enabled_channels_succeeded(&item));

    let handoff = build_syndication_handoff_payload(&item, None).expect("build handoff");
    assert_eq!(handoff.item_id, "mock-item");
    assert_eq!(
        handoff.channels,
        vec!["twitter".to_string(), "opencollective".to_string()]
    );
}

#[tokio::test]
async fn partial_channel_failure_is_reported_without_short_circuiting() {
    let item = UnifiedNewsItem {
        id: "mock-item-failure".to_string(),
        title: "T".to_string(),
        author: "A".to_string(),
        published_at: Utc::now(),
        tags: vec![],
        content_markdown: "body".to_string(),
        syndication: SyndicationConfig {
            social: vec![vox_publisher::types::SocialChannel::Twitter],
            forge: None,
            open_collective: Some(OpenCollectiveConfig {
                is_private: false,
                scheduled_publish_at: None,
            }),
            crates_io: None,
            rss: false,
            dry_run: false,
            ..Default::default()
        },
        topic_pack: None,
    };

    // Provide twitter token so twitter queues, omit open_collective token so open_collective fails
    let publisher = Publisher::new(PublisherConfig {
        twitter_bearer_token: Some("bearer".into()),
        open_collective_token: None,
        dry_run: false,
        ..Default::default()
    });
    let out = publisher.publish_all(&item).await.expect("publish");
    assert!(matches!(out.twitter, ChannelOutcome::HandedOff { .. }));
    assert!(matches!(out.open_collective, ChannelOutcome::Failed { .. }));
    assert!(out.has_failures());
}

fn item_with(content: &str, syndication: SyndicationConfig) -> UnifiedNewsItem {
    UnifiedNewsItem {
        id: "gap-item".to_string(),
        title: "T".to_string(),
        author: "A".to_string(),
        published_at: Utc::now(),
        tags: vec![],
        content_markdown: content.to_string(),
        syndication,
        topic_pack: None,
    }
}

#[tokio::test]
async fn live_hacker_news_is_not_reported_as_published() {
    let item = item_with(
        "body",
        SyndicationConfig {
            hacker_news: true,
            ..Default::default()
        },
    );
    let out = Publisher::new(PublisherConfig {
        dry_run: false,
        ..Default::default()
    })
    .publish_all(&item)
    .await
    .expect("publish");
    // Vox only builds a submit link; nothing is posted until a human opens it.
    assert!(!out.all_enabled_channels_succeeded(&item));
    assert!(matches!(
        &out.hacker_news,
        ChannelOutcome::HandedOff { handoff_id } if handoff_id.starts_with("https://news.ycombinator.com/submitlink?")
    ));
}

#[tokio::test]
async fn rss_description_survives_cdata_terminator_in_body() {
    let tmp = tempfile::tempdir().unwrap();
    let site = vox_publisher::NewsSiteConfig {
        rss_feed_path: tmp.path().join("feed.xml"),
        ..Default::default()
    };
    let body = "a[b[0]]> still body";
    let item = item_with(body, SyndicationConfig::default());
    vox_publisher::adapters::rss::update_feed(&item, &site)
        .await
        .expect("feed");
    let xml = std::fs::read_to_string(&site.rss_feed_path).unwrap();

    let mut reader = quick_xml::Reader::from_str(&xml);
    let mut cdata = String::new();
    loop {
        match reader.read_event().expect("well-formed feed") {
            quick_xml::events::Event::CData(t) => cdata.push_str(std::str::from_utf8(&t).unwrap()),
            quick_xml::events::Event::Eof => break,
            _ => {}
        }
    }
    assert_eq!(cdata, body);
}
