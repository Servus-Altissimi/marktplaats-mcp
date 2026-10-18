//! Drives the real server through an in-process client over a duplex pipe,
//! with the network seam replaced by a scripted fake. No network.

use std::sync::{Arc, Mutex};

use marktplaats::{Error, Fetch, Server};
use rmcp::{
    ClientHandler, RoleClient, ServiceExt,
    model::{
        CallToolRequestParams, CallToolResult, NumberOrString, ProgressNotificationParam, ProgressToken,
        RequestParamsMeta,
    },
    service::{NotificationContext, RunningService},
};
use serde_json::{Value, json};

const SEARCH: &str = include_str!("fixtures/search.json");
const LISTING: &str = include_str!("fixtures/listing.html");
const LISTING_URL: &str = "https://www.marktplaats.nl/v/fietsen-en-brommers/fietsen-dames-damesfietsen/m4-fiets";

// Every advertised tool must have a test below; the registration test checks this list.
const TESTED: [&str; 5] = ["categories", "listing_details", "price_stats", "search", "status"];

type Route = (&'static str, Result<String, Error>);

/// Answers each request with the first route whose needle occurs in the URL,
/// records every URL, and fails any request it has no route for.
#[derive(Clone)]
struct Fake {
    routes: Arc<Vec<Route>>,
    seen: Arc<Mutex<Vec<String>>>,
}

impl Fake {
    fn new(routes: Vec<Route>) -> Self {
        Self { routes: Arc::new(routes), seen: Arc::default() }
    }

    fn seen(&self) -> Vec<String> {
        self.seen.lock().unwrap().clone()
    }
}

impl Fetch for Fake {
    async fn get(&self, url: &str, _accept: &'static str) -> Result<String, Error> {
        self.seen.lock().unwrap().push(url.to_string());
        self.routes
            .iter()
            .find(|(needle, _)| url.contains(needle))
            .map(|(_, response)| response.clone())
            .unwrap_or_else(|| Err(Error::Transport(format!("fake has no route for {url}"))))
    }
}

/// One progress notification: (progress, total).
type Step = (f64, Option<f64>);

#[derive(Clone, Default)]
struct Recorder {
    progress: Arc<Mutex<Vec<Step>>>,
}

impl ClientHandler for Recorder {
    async fn on_progress(&self, params: ProgressNotificationParam, _context: NotificationContext<RoleClient>) {
        self.progress.lock().unwrap().push((params.progress, params.total));
    }
}

type Client = RunningService<RoleClient, Recorder>;

async fn connect(fake: &Fake) -> (Client, Recorder) {
    let (server_io, client_io) = tokio::io::duplex(1 << 16);
    let server = Server::new(fake.clone());
    tokio::spawn(async move {
        if let Ok(running) = server.serve(server_io).await {
            let _ = running.waiting().await;
        }
    });
    let recorder = Recorder::default();
    let client = recorder.clone().serve(client_io).await.expect("client connects");
    (client, recorder)
}

fn params(name: &'static str, args: Value) -> CallToolRequestParams {
    CallToolRequestParams::new(name).with_arguments(args.as_object().expect("object args").clone())
}

/// Calls a tool and checks any structured result against the tool's outputSchema,
/// as a strict client such as Claude Code does.
async fn call(client: &Client, name: &'static str, args: Value) -> CallToolResult {
    let result = client.call_tool(params(name, args)).await.expect("tool call answers");
    if let Some(content) = &result.structured_content {
        let tools = client.list_all_tools().await.unwrap();
        let tool = tools.iter().find(|t| t.name == name).unwrap();
        let schema = Value::Object((**tool.output_schema.as_ref().expect("output schema")).clone());
        if let Err(e) = conforms(content, &schema, &schema, "$") {
            panic!("{name} output breaks its outputSchema: {e}");
        }
    }
    result
}

/// The subset of JSON Schema that schemars emits: $ref, anyOf/oneOf/allOf, type,
/// const, required, properties, additionalProperties and items.
fn conforms(value: &Value, schema: &Value, root: &Value, path: &str) -> Result<(), String> {
    if let Some(name) = schema["$ref"].as_str().and_then(|r| r.strip_prefix("#/$defs/")) {
        return conforms(value, &root["$defs"][name], root, path);
    }
    for key in ["anyOf", "oneOf"] {
        if let Some(branches) = schema[key].as_array()
            && !branches.iter().any(|b| conforms(value, b, root, path).is_ok())
        {
            return Err(format!("{path}: matches no {key} branch: {value}"));
        }
    }
    for branch in schema["allOf"].as_array().into_iter().flatten() {
        conforms(value, branch, root, path)?;
    }
    if let Some(expected) = schema.get("const")
        && expected != value
    {
        return Err(format!("{path}: {value} is not {expected}"));
    }
    let types: Vec<&str> = match &schema["type"] {
        Value::String(t) => vec![t.as_str()],
        Value::Array(ts) => ts.iter().filter_map(Value::as_str).collect(),
        _ => vec![],
    };
    let kind = match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(n) if n.is_f64() => "number",
        Value::Number(_) => "integer",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    };
    if !types.is_empty() && !types.iter().any(|t| *t == kind || (*t == "number" && kind == "integer")) {
        return Err(format!("{path}: {kind} where the schema says {types:?}"));
    }
    if let Value::Object(fields) = value {
        for key in schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            if !fields.contains_key(key) {
                return Err(format!("{path}: missing required {key:?}"));
            }
        }
        for (key, field) in fields {
            let at = format!("{path}.{key}");
            match (schema["properties"].get(key), &schema["additionalProperties"]) {
                (Some(property), _) => conforms(field, property, root, &at)?,
                (None, Value::Bool(false)) => return Err(format!("{at}: not in the schema")),
                (None, extra @ Value::Object(_)) => conforms(field, extra, root, &at)?,
                (None, _) => {}
            }
        }
    }
    if let (Value::Array(items), Some(item_schema)) = (value, schema.get("items")) {
        for (i, item) in items.iter().enumerate() {
            conforms(item, item_schema, root, &format!("{path}[{i}]"))?;
        }
    }
    Ok(())
}

fn text(result: &CallToolResult) -> String {
    result.content.iter().filter_map(|c| c.as_text()).map(|t| t.text.as_str()).collect()
}

fn data(result: &CallToolResult) -> Value {
    assert_ne!(result.is_error, Some(true), "{}", text(result));
    result.structured_content.clone().expect("structured content")
}

#[tokio::test]
async fn registration() {
    let (client, _) = connect(&Fake::new(vec![])).await;
    let tools = client.list_all_tools().await.unwrap();
    let mut names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
    names.sort_unstable();
    assert_eq!(names, TESTED);
    for tool in &tools {
        let hints = tool.annotations.as_ref().expect("annotations");
        assert_eq!(hints.read_only_hint, Some(true), "{}", tool.name);
        assert_eq!(hints.open_world_hint, Some(true), "{}", tool.name);
        assert!(tool.output_schema.is_some(), "{}", tool.name);
    }
    for name in ["search", "price_stats"] {
        let tool = tools.iter().find(|t| t.name == name).unwrap();
        let schema = Value::Object((*tool.input_schema).clone());
        assert_eq!(schema["additionalProperties"], json!(false), "{name}");
        assert_eq!(schema["$defs"]["Query"]["additionalProperties"], json!(false), "{name}");
    }
}

#[tokio::test]
async fn search_compacts() {
    let fake = Fake::new(vec![("query=fiets", Ok(SEARCH.into()))]);
    let (client, _) = connect(&fake).await;
    let result = data(&call(&client, "search", json!({"queries": [{"query": "fiets"}]})).await);
    let page = &result["results"][0];
    assert_eq!(page["total"], 7500);
    assert_eq!(page["filtered_out"], 1, "the reserved listing is dropped");
    let first = &page["listings"][0];
    let today = chrono::Local::now().date_naive().to_string();
    assert_eq!(first["url"], "https://www.marktplaats.nl/v/fietsen-en-brommers/fietsen-dames-damesfietsen/m1-fiets");
    assert_eq!(
        first["image"],
        "https://images.marktplaats.com/api/v1/hz-mp-pro-listing/images/m1?rule=ecg_mp_eps$_84.jpg"
    );
    assert_eq!(first["posted"], today.as_str());
    assert_eq!(first["distance_km"], 2.0);
    assert_eq!(first["top_ad"], true);
    assert_eq!(first["attributes"]["condition"], "Zo goed als nieuw");
    assert_eq!(first["description"].as_str().unwrap().chars().count(), 300);
    assert!(first.get("sellerInformation").is_none());
    assert_eq!(first["seller"], json!({"id": 1, "name": "verkoper", "verified": true}));
    assert_eq!(first["category_id"], 447);
    assert!(page.get("facets").is_none(), "facets only on request");
    let free = &page["listings"][3];
    assert_eq!(free["id"], "m5");
    assert_eq!(free["distance_km"], Value::Null);
}

#[tokio::test]
async fn search_sends_working_filters() {
    let fake = Fake::new(vec![("lrp/api/search", Ok(SEARCH.into()))]);
    let (client, _) = connect(&fake).await;
    let args = json!({"queries": [
        {
            "query": "gazelle fiets", "postcode": "1012 js", "min_price": 40, "max_price": 150, "category_id": 445,
            "subcategory_ids": [447, 451], "attributes": [{"key": "condition", "value": "Zo goed als nieuw"}],
            "days_since_upload": 1, "sort": "newest", "limit": 500
        },
        {"seller_id": 123456, "limit": 10},
    ]});
    data(&call(&client, "search", args).await);
    assert_eq!(
        fake.seen(),
        [
            "https://www.marktplaats.nl/lrp/api/search?limit=100&offset=0&query=gazelle%20fiets\
         &postcode=1012JS&distanceMeters=8000&l1CategoryId=445\
         &l2CategoryIds%5B%5D=447&l2CategoryIds%5B%5D=451\
         &attributeRanges%5B%5D=PriceCents%3A4000%3A15000\
         &attributesByKey%5B%5D=condition%3AZo%20goed%20als%20nieuw\
         &attributesByKey%5B%5D=offeredSince%3AGisteren\
         &sortBy=SORT_INDEX&sortOrder=DECREASING",
            "https://www.marktplaats.nl/lrp/api/search?limit=10&offset=0&sellerIds%5B%5D=123456",
        ]
    );
}

#[tokio::test]
async fn search_returns_facets() {
    let fake = Fake::new(vec![("lrp/api/search", Ok(SEARCH.into()))]);
    let (client, _) = connect(&fake).await;
    let result = data(&call(&client, "search", json!({"queries": [{"query": "fiets", "facets": true}]})).await);
    let facets = &result["results"][0]["facets"];
    assert_eq!(
        facets["categories"],
        json!([
            {"id": 447, "name": "Fietsen | Dames | Damesfietsen", "parent_id": 445, "count": 5883},
            {"id": 451, "name": "Elektrische fietsen", "parent_id": 445, "count": 2466},
        ])
    );
    assert_eq!(
        facets["attributes"],
        json!([{"key": "condition", "label": "Conditie", "values": [
            {"value": "Nieuw", "count": 1626}, {"value": "Gebruikt", "count": 10626}
        ]}]),
        "offeredSince is days_since_upload's job"
    );
}

#[tokio::test]
async fn search_caps_padded_page() {
    let fake = Fake::new(vec![("lrp/api/search", Ok(SEARCH.into()))]);
    let (client, _) = connect(&fake).await;
    let result = data(&call(&client, "search", json!({"queries": [{"query": "fiets", "limit": 2}]})).await);
    let ids: Vec<&str> =
        result["results"][0]["listings"].as_array().unwrap().iter().map(|l| l["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["m1"], "fixture's first two, minus reserved m2");
}

#[tokio::test(start_paused = true)]
async fn search_applies_local_filters() {
    let fake = Fake::new(vec![("query=fiets", Ok(SEARCH.into()))]);
    let (client, _) = connect(&fake).await;
    let args = json!({"queries": [
        {"query": "fiets", "exclude_minimum_price": true, "exclude_bidding": true},
        {"query": "fiets", "only_free": true},
    ]});
    let result = data(&call(&client, "search", args).await);
    let ids = |i: usize| -> Vec<String> {
        result["results"][i]["listings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["id"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(ids(0), ["m1", "m5"]);
    assert_eq!(ids(1), ["m5"]);
    assert_eq!(result["results"][1]["filtered_out"], 4);
}

#[tokio::test(start_paused = true)]
async fn search_keeps_going() {
    let fake = Fake::new(vec![("query=fiets", Ok(SEARCH.into())), ("query=lamp", Err(Error::Status(503)))]);
    let (client, _) = connect(&fake).await;
    let result = call(&client, "search", json!({"queries": [{"query": "fiets"}, {"query": "lamp"}]})).await;
    let result = data(&result);
    assert_eq!(result["results"][0]["listings"].as_array().unwrap().len(), 4);
    assert_eq!(result["results"][1]["error"], "upstream returned HTTP 503");
    assert_eq!(result["results"][1]["listings"], json!([]));
}

#[tokio::test(start_paused = true)]
async fn search_all_failed() {
    let fake = Fake::new(vec![("lrp/api/search", Err(Error::Status(400)))]);
    let (client, _) = connect(&fake).await;
    let result = call(&client, "search", json!({"queries": [{"query": "fiets"}, {"query": "lamp"}]})).await;
    assert_eq!(result.is_error, Some(true));
    assert_eq!(
        text(&result),
        "every item failed upstream:\nfiets: upstream returned HTTP 400\nlamp: upstream returned HTTP 400"
    );
}

#[tokio::test]
async fn search_rejects_before_sending() {
    let fake = Fake::new(vec![("lrp/api/search", Ok(SEARCH.into()))]);
    let (client, _) = connect(&fake).await;
    let args = json!({"queries": [
        {"query": "fiets", "postcode": "1000"},
        {"query": "fiets", "platform": "2dehands", "distance_km": 5, "category_id": 7},
    ]});
    let result = call(&client, "search", args).await;
    assert_eq!(result.is_error, Some(true));
    assert_eq!(
        text(&result),
        "nothing was sent; fix these arguments:\n\
         queries[0].postcode: \"1000\" is not a Dutch postcode like 1234AB\n\
         queries[1].distance_km: needs a postcode\n\
         queries[1].category_id: 7 is not a top-level category; see the categories tool"
    );
    assert!(fake.seen().is_empty());
}

#[tokio::test]
async fn search_rejects_bad_shape() {
    let fake = Fake::new(vec![]);
    let (client, _) = connect(&fake).await;
    let typo = call(&client, "search", json!({"queries": [{"query": "fiets", "maxprice": 5}]})).await;
    assert_eq!(typo.is_error, Some(true));
    assert!(text(&typo).contains("unknown field `maxprice`"), "{}", text(&typo));

    let none = call(&client, "search", json!({"queries": []})).await;
    assert_eq!(text(&none), "queries: pass 1 to 10 queries, got 0");

    let many: Vec<Value> = (0..11).map(|i| json!({"query": format!("q{i}")})).collect();
    let many = call(&client, "search", json!({"queries": many})).await;
    assert_eq!(text(&many), "queries: pass 1 to 10 queries, got 11");

    let big: Vec<Value> = (0..4).map(|i| json!({"query": format!("q{i}"), "limit": 100})).collect();
    let big = call(&client, "search", json!({"queries": big})).await;
    assert!(text(&big).ends_with("queries: limits add up to 400; at most 300 listings per call"), "{}", text(&big));
    assert!(fake.seen().is_empty());
}

#[tokio::test(start_paused = true)]
async fn search_reports_progress() {
    let fake = Fake::new(vec![("lrp/api/search", Ok(SEARCH.into()))]);
    let (client, recorder) = connect(&fake).await;
    let mut request = params("search", json!({"queries": [{"query": "fiets"}, {"query": "lamp"}, {"query": "stoel"}]}));
    request.set_progress_token(ProgressToken(NumberOrString::Number(7)));
    let result = client.call_tool(request).await.unwrap();
    data(&result);
    // Notifications may trail the response by a scheduler turn.
    tokio::task::yield_now().await;
    assert_eq!(*recorder.progress.lock().unwrap(), [(1.0, Some(3.0)), (2.0, Some(3.0)), (3.0, Some(3.0))]);
}

#[tokio::test(start_paused = true)]
async fn listing_details_reads_bids() {
    let fake = Fake::new(vec![("/v/", Ok(LISTING.into()))]);
    let (client, _) = connect(&fake).await;
    let result = call(&client, "listing_details", json!({"urls": [format!("{LISTING_URL}?ref=x#bids")]})).await;
    assert!(!text(&result).contains("bieder-een"), "bidder names never leave the server");
    let result = data(&result);
    let entry = &result["listings"][0];
    assert_eq!(entry["url"], LISTING_URL);
    let detail = &entry["detail"];
    assert_eq!(detail["description"], "Vintage Gazelle uit 1985.\n\nOphalen in Utrecht & contant betalen.");
    assert_eq!(detail["attributes"], json!({"Conditie": "Gebruikt", "Merk": "Gazelle"}));
    assert_eq!(
        detail["seller"],
        json!({"id": 9, "name": "verkoper", "kind": "CONSUMER", "active_years": 4, "city": "Utrecht"})
    );
    assert_eq!(detail["category"]["parent_id"], 445);
    assert_eq!(detail["delivery"], "Ophalen");
    assert_eq!(
        detail["images"][1],
        "https://images.marktplaats.com/api/v1/hz-mp-pro-listing/images/m4b?rule=ecg_mp_eps$_84.jpg"
    );
    assert_eq!(detail["highest_bid_cents"], 9100);
    assert_eq!(detail["minimum_bid_cents"], 7800);
    assert_eq!(detail["bid_count"], 2);
    assert_eq!(detail["last_bid_at"], "2026-10-10T09:00:00Z");
    assert_eq!(detail["views"], 259);
    assert_eq!(fake.seen(), [LISTING_URL]);
}

#[tokio::test]
async fn listing_details_refuses_foreign() {
    let fake = Fake::new(vec![("", Ok(LISTING.into()))]);
    let (client, _) = connect(&fake).await;
    let args =
        json!({"urls": [LISTING_URL, "http://169.254.169.254/v/latest", "https://www.marktplaats.nl/u/seller/1"]});
    let result = call(&client, "listing_details", args).await;
    assert_eq!(result.is_error, Some(true));
    let message = text(&result);
    assert!(message.starts_with("nothing was sent"), "{message}");
    assert!(
        message.contains("urls[1]: \"http://169.254.169.254/v/latest\" is not on https://www.marktplaats.nl"),
        "{message}"
    );
    assert!(message.contains("urls[2]: \"https://www.marktplaats.nl/u/seller/1\" is not a listing URL"), "{message}");
    assert!(fake.seen().is_empty());
}

#[tokio::test(start_paused = true)]
async fn listing_details_keeps_going() {
    let fake = Fake::new(vec![("m4-fiets", Ok(LISTING.into())), ("gone", Err(Error::Status(404)))]);
    let (client, _) = connect(&fake).await;
    let gone = "https://www.2dehands.be/v/fietsen/gone";
    let result = data(&call(&client, "listing_details", json!({"urls": [LISTING_URL, gone]})).await);
    assert_eq!(result["listings"][0]["detail"]["item_id"], "m4");
    assert_eq!(result["listings"][1]["url"], gone);
    assert_eq!(result["listings"][1]["error"], "upstream returned HTTP 404");
    assert!(result["listings"][1].get("detail").is_none());
}

#[tokio::test]
async fn categories_lists() {
    let fake = Fake::new(vec![]);
    let (client, _) = connect(&fake).await;
    let result = data(&call(&client, "categories", json!({})).await);
    let categories = result["categories"].as_array().unwrap();
    assert_eq!(result["parent_id"], Value::Null);
    assert_eq!(categories.len(), 36);
    assert!(categories.contains(&json!({"id": 445, "name": "Fietsen en Brommers"})));
    assert!(fake.seen().is_empty());
}

#[tokio::test]
async fn categories_lists_subcategories() {
    let fake = Fake::new(vec![("lrp/api/search", Ok(SEARCH.into()))]);
    let (client, _) = connect(&fake).await;
    let result = data(&call(&client, "categories", json!({"parent_id": 445, "platform": "2dehands"})).await);
    assert_eq!(
        result,
        json!({"parent_id": 445, "categories": [
            {"id": 447, "name": "Fietsen | Dames | Damesfietsen"},
            {"id": 451, "name": "Elektrische fietsen"},
        ]})
    );
    assert_eq!(fake.seen(), ["https://www.2dehands.be/lrp/api/search?limit=1&offset=0&l1CategoryId=445"]);

    let bad = call(&client, "categories", json!({"parent_id": 447})).await;
    assert_eq!(bad.is_error, Some(true));
    assert!(text(&bad).contains("parent_id: 447 is not a top-level category"), "{}", text(&bad));
    assert_eq!(fake.seen().len(), 1);
}

/// A search page of `n` FIXED listings priced 1..=n euros, ids starting at `first`.
fn priced_page(first: u32, n: u32) -> String {
    let listings: Vec<Value> = (first..first + n)
        .map(|i| {
            json!({"itemId": format!("m{i}"), "title": "fiets", "priceInfo": {"priceCents": (i - first + 1) * 100, "priceType": "FIXED"},
                   "vipUrl": format!("/v/a/b/m{i}")})
        })
        .collect();
    json!({"listings": listings, "totalResultCount": 900}).to_string()
}

#[tokio::test(start_paused = true)]
async fn price_stats_pages_and_dedups() {
    let fake = Fake::new(vec![
        ("offset=0&", Ok(priced_page(0, 100))),
        // Overlaps the first page by 50: a listing moved between requests.
        ("offset=100&", Ok(priced_page(50, 100))),
        ("offset=200&", Ok(priced_page(500, 20))),
    ]);
    let (client, _) = connect(&fake).await;
    let args = json!({"queries": [{"query": "fiets", "category_id": 445}], "sample": 250});
    let result = data(&call(&client, "price_stats", args).await);
    let stats = &result["results"][0];
    assert_eq!(stats["total"], 900);
    assert_eq!(stats["sampled"], 170, "100 + 50 new + 20");
    assert_eq!(stats["priced"], 170);
    assert_eq!(stats["min_cents"], 100);
    assert_eq!(stats["max_cents"], 10000);
    assert_eq!(stats["by_price_type"], json!({"FIXED": 170}));
    let seen = fake.seen();
    assert_eq!(seen.len(), 3);
    assert!(seen[2].contains("limit=50&offset=200&"), "{}", seen[2]);
}

#[tokio::test(start_paused = true)]
async fn price_stats_reads_past_short_pages() {
    let fake = Fake::new(vec![
        ("offset=0&", Ok(priced_page(0, 55))),
        ("offset=100&", Ok(priced_page(100, 40))),
        ("offset=200&", Ok(priced_page(0, 0))),
    ]);
    let (client, _) = connect(&fake).await;
    let args = json!({"queries": [{"query": "fiets"}], "sample": 300});
    let result = data(&call(&client, "price_stats", args).await);
    assert_eq!(result["results"][0]["sampled"], 95);
    assert_eq!(fake.seen().len(), 3);
}

#[tokio::test(start_paused = true)]
async fn price_stats_keeps_going() {
    let fake = Fake::new(vec![("query=fiets", Ok(SEARCH.into())), ("query=lamp", Err(Error::Status(503)))]);
    let (client, _) = connect(&fake).await;
    let args = json!({"queries": [{"query": "fiets"}, {"query": "lamp"}], "sample": 250});
    let result = data(&call(&client, "price_stats", args).await);
    let fiets = &result["results"][0];
    // The same 5 listings on all three pages count once; reserved m2 is filtered.
    assert_eq!(fiets["sampled"], 4);
    assert_eq!(fiets["priced"], 1);
    assert_eq!(fiets["median_cents"], 17500);
    assert_eq!(result["results"][1]["error"], "upstream returned HTTP 503");
    assert_eq!(result["results"][1]["median_cents"], Value::Null);
    assert_eq!(fake.seen().len(), 4);
}

#[tokio::test]
async fn price_stats_rejects_paging_args() {
    let fake = Fake::new(vec![]);
    let (client, _) = connect(&fake).await;
    let args =
        json!({"queries": [{"query": "fiets", "sort": "price_low", "limit": 10, "facets": true}], "sample": 301});
    let result = call(&client, "price_stats", args).await;
    assert_eq!(result.is_error, Some(true));
    assert_eq!(
        text(&result),
        "nothing was sent; fix these arguments:\n\
         sample: must be 1 to 300\n\
         queries[0].sort: price_stats samples in relevance order; leave sort out\n\
         queries[0].limit: price_stats pages itself; use sample instead of limit and offset\n\
         queries[0].facets: only search returns facets"
    );
    let many: Vec<Value> = (0..6).map(|i| json!({"query": format!("q{i}")})).collect();
    let many = call(&client, "price_stats", json!({"queries": many})).await;
    assert_eq!(text(&many), "queries: pass 1 to 5 queries, got 6");
    assert!(fake.seen().is_empty());
}

#[tokio::test]
async fn status_reports_each_platform() {
    let fake = Fake::new(vec![
        ("marktplaats.nl", Ok(SEARCH.into())),
        ("2dehands.be", Err(Error::Transport("timed out".into()))),
    ]);
    let (client, _) = connect(&fake).await;
    let result = data(&call(&client, "status", json!({})).await);
    assert_eq!(
        result["platforms"],
        json!([
            {"platform": "marktplaats", "ok": true, "detail": "search answered, about 7500 matches for \"fiets\""},
            {"platform": "2dehands", "ok": false, "detail": "request failed: timed out"},
        ])
    );
}
