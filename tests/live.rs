//! Against the real sites. Opt-in: `cargo test --test live -- --ignored`.

use marktplaats::{Http, Server};
use rmcp::{RoleClient, ServiceExt, model::CallToolRequestParams, service::RunningService};
use serde_json::{Value, json};

async fn connect() -> RunningService<RoleClient, ()> {
    let (server_io, client_io) = tokio::io::duplex(1 << 16);
    let server = Server::new(Http::new().unwrap());
    tokio::spawn(async move {
        if let Ok(running) = server.serve(server_io).await {
            let _ = running.waiting().await;
        }
    });
    ().serve(client_io).await.unwrap()
}

async fn call(client: &RunningService<RoleClient, ()>, name: &'static str, args: Value) -> Value {
    let params = CallToolRequestParams::new(name).with_arguments(args.as_object().unwrap().clone());
    let result = client.call_tool(params).await.unwrap();
    assert_ne!(result.is_error, Some(true), "{:?}", result.content);
    result.structured_content.unwrap()
}

fn organic(page: &Value) -> Vec<&Value> {
    page["listings"].as_array().unwrap().iter().filter(|l| l["top_ad"] == false).collect()
}

#[tokio::test]
#[ignore = "hits marktplaats.nl and 2dehands.be"]
async fn filters_hold() {
    let client = connect().await;
    let args = json!({"queries": [
        {"query": "fiets", "postcode": "1012JS", "distance_km": 10, "sort": "distance", "limit": 20},
        {"query": "fiets", "attributes": [{"key": "condition", "value": "Nieuw"}], "limit": 20},
        {"query": "fiets", "max_price": 25, "exclude_bidding": true, "exclude_minimum_price": true, "limit": 20},
        {"query": "fiets", "platform": "2dehands", "postcode": "1000", "category_id": 445, "limit": 5},
    ]});
    let result = call(&client, "search", args).await;
    let pages = result["results"].as_array().unwrap();
    for page in pages {
        assert!(page.get("error").is_none(), "{page}");
        assert!(!page["listings"].as_array().unwrap().is_empty(), "{page}");
    }

    let distances: Vec<f64> = organic(&pages[0]).iter().map(|l| l["distance_km"].as_f64().unwrap()).collect();
    assert!(distances.windows(2).all(|w| w[0] <= w[1]), "sorted by distance: {distances:?}");
    assert!(distances.iter().all(|d| *d <= 10.0), "{distances:?}");

    for listing in organic(&pages[1]) {
        assert_eq!(listing["attributes"]["condition"], "Nieuw", "{listing}");
    }
    for listing in pages[2]["listings"].as_array().unwrap() {
        assert!(listing["price_cents"].as_i64().unwrap_or(0) <= 2500, "{listing}");
    }
    for listing in pages[3]["listings"].as_array().unwrap() {
        assert!(
            listing["url"].as_str().unwrap().starts_with("https://www.2dehands.be/v/fietsen-en-brommers/"),
            "{listing}"
        );
    }
}

#[tokio::test]
#[ignore = "hits marktplaats.nl"]
async fn reads_live_bids() {
    let client = connect().await;
    let result =
        call(&client, "search", json!({"queries": [{"query": "fiets", "sort": "newest", "limit": 100}]})).await;
    let url = result["results"][0]["listings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["price_type"] == "MIN_BID")
        .expect("a MIN_BID listing among the newest 100")["url"]
        .clone();
    let details = call(&client, "listing_details", json!({"urls": [url]})).await;
    let detail = &details["listings"][0]["detail"];
    assert_eq!(detail["bidding"], true, "{details}");
    assert!(detail["posted_at"].is_string(), "{details}");
}

#[tokio::test]
#[ignore = "hits marktplaats.nl and 2dehands.be"]
async fn status_ok() {
    let client = connect().await;
    let status = call(&client, "status", json!({})).await;
    for platform in status["platforms"].as_array().unwrap() {
        assert_eq!(platform["ok"], true, "{platform}");
    }
}

#[tokio::test]
#[ignore = "hits marktplaats.nl"]
async fn new_filters_hold() {
    let client = connect().await;
    let args = json!({"queries": [
        {"query": "gazelle", "category_id": 445, "subcategory_ids": [451], "limit": 20, "facets": true},
        {"query": "gazelle", "min_price": 3000, "limit": 20},
        {"query": "fiets", "days_since_upload": 0, "limit": 20},
    ]});
    let result = call(&client, "search", args).await;
    let pages = result["results"].as_array().unwrap();
    for listing in organic(&pages[0]) {
        assert_eq!(listing["category_id"], 451, "{listing}");
    }
    let facets = &pages[0]["facets"];
    assert!(facets["attributes"].as_array().unwrap().iter().any(|a| a["key"] == "brand"), "{facets}");
    for listing in organic(&pages[1]) {
        assert!(listing["price_cents"].as_i64().unwrap() >= 300_000, "{listing}");
    }
    let today = chrono::Local::now().date_naive().to_string();
    assert_eq!(pages[2]["filtered_out"], 0, "the site applied the age filter itself: {}", pages[2]);
    for listing in organic(&pages[2]) {
        assert_eq!(listing["posted"], today.as_str(), "{listing}");
    }

    let seller = pages[1]["listings"][0]["seller"]["id"].clone();
    let by_seller = call(&client, "search", json!({"queries": [{"seller_id": seller, "limit": 10}]})).await;
    for listing in by_seller["results"][0]["listings"].as_array().unwrap() {
        assert_eq!(listing["seller"]["id"], seller, "{listing}");
    }
}

#[tokio::test]
#[ignore = "hits marktplaats.nl"]
async fn reads_full_listing() {
    let client = connect().await;
    let result = call(&client, "search", json!({"queries": [{"query": "gazelle fiets", "limit": 5}]})).await;
    let url = result["results"][0]["listings"][0]["url"].clone();
    let details = call(&client, "listing_details", json!({"urls": [url]})).await;
    let detail = &details["listings"][0]["detail"];
    assert!(detail["description"].as_str().is_some_and(|d| d.len() > 20), "{details}");
    assert!(!detail["description"].as_str().unwrap().contains('<'), "{details}");
    assert!(!detail["attributes"].as_object().unwrap().is_empty(), "{details}");
    assert!(detail["seller"]["id"].is_u64(), "{details}");
    assert!(detail["category"]["parent_id"].is_u64(), "{details}");
    assert!(detail["images"][0].as_str().unwrap().ends_with("$_84.jpg"), "{details}");
}

#[tokio::test]
#[ignore = "hits marktplaats.nl and 2dehands.be"]
async fn subcategories_and_prices() {
    let client = connect().await;
    for platform in ["marktplaats", "2dehands"] {
        let tree = call(&client, "categories", json!({"parent_id": 445, "platform": platform})).await;
        let ids: Vec<u64> = tree["categories"].as_array().unwrap().iter().map(|c| c["id"].as_u64().unwrap()).collect();
        assert!(ids.contains(&451), "{platform}: {tree}");
    }

    let args = json!({"queries": [{"query": "gazelle", "category_id": 445, "subcategory_ids": [451]}], "sample": 150});
    let stats = call(&client, "price_stats", args).await;
    let s = &stats["results"][0];
    // More than the short first page the site tends to return.
    assert!(s["sampled"].as_u64().unwrap() > 60, "{stats}");
    let order: Vec<i64> = ["min_cents", "p25_cents", "median_cents", "p75_cents", "max_cents"]
        .iter()
        .map(|k| s[k].as_i64().unwrap())
        .collect();
    assert!(order.windows(2).all(|w| w[0] <= w[1]), "{stats}");
    // An e-bike's median asking price is well above 100 euros.
    assert!(order[2] > 10_000, "{stats}");
}
