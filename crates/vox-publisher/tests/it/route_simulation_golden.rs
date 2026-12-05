//! Golden snapshot: stable `SyndicationResult` for route simulation (hourglass — few integration tests).

use chrono::{TimeZone, Utc};
use serde::Deserialize;
use vox_publisher::types::{SyndicationConfig, UnifiedNewsItem};
use vox_publisher::{Publisher, PublisherConfig};

#[derive(Deserialize)]
struct MetadataFixture {
    #[serde(default)]
    published_at: Option<chrono::DateTime<Utc>>,
    tags: Vec<String>,
    syndication: SyndicationConfig,
}

fn golden_item() -> UnifiedNewsItem {
    let meta: MetadataFixture =
        serde_json::from_str(include_str!("../fixtures/golden_route_metadata.json"))
            .expect("golden_route_metadata.json");
    UnifiedNewsItem {
        id: "golden-route-001".to_string(),
        title: "Golden route item".to_string(),
        author: "Vox".to_string(),
        published_at: meta
            .published_at
            .unwrap_or_else(|| Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 0).unwrap()),
        tags: meta.tags,
        content_markdown: "Hello world for golden route.".to_string(),
        syndication: meta.syndication,
        topic_pack: None,
    }
}

#[tokio::test]
async fn route_simulation_matches_golden_snapshot() {
    let item = golden_item();
    let out = Publisher::new(PublisherConfig::default())
        .publish_all(&item)
        .await
        .expect("publish");
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/route_simulation_golden.json"))
            .expect("route_simulation_golden.json");
    let actual = serde_json::to_value(&out).expect("serialize result");
    if std::env::var("UPDATE_GOLDEN").as_deref() == Ok("1") {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/route_simulation_golden.json");
        std::fs::write(path, serde_json::to_string(&actual).unwrap()).unwrap();
    } else {
        assert_eq!(actual, expected);
    }
}
