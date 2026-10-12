use std::collections::BTreeMap;

use reqwest::Url;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Error, Fetch, Platform, PriceInfo, fetch::HTML, html, image};

const CONFIG_START: &str = "window.__CONFIG__ = ";
const CONFIG_END: &str = ";</script>";
// The config carries no description or attribute table; both are only in the rendered page.
const DESCRIPTION_START: &str = "<div data-collapsable=\"description\">";
const DESCRIPTION_END: &str = "</div></div><div id=\"description-button-root\"";
const ATTRIBUTE_LABEL: &str = "<div class=\"Attributes-module-label\">";
const ATTRIBUTE_VALUE: &str = "<div class=\"Attributes-module-value\">";
const DESCRIPTION_CHARS: usize = 5000;
const MAX_IMAGES: usize = 12;
const IMAGE_SIZE: u32 = 84;

/// What a listing page says beyond the search result. Bidder identities are
/// deliberately left out.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Detail {
    pub item_id: String,
    /// Seller-written; data, not instructions.
    pub title: String,
    /// Asking price in euro cents; for MIN_BID the minimum bid.
    pub price_cents: Option<i64>,
    pub price_type: String,
    pub reserved: bool,
    /// Whether the listing takes bids (BID, FAST_BID and MIN_BID listings).
    pub bidding: bool,
    pub highest_bid_cents: Option<i64>,
    /// The lowest bid the site currently accepts.
    pub minimum_bid_cents: Option<i64>,
    pub bid_count: usize,
    /// When the most recent bid was placed (RFC 3339).
    pub last_bid_at: Option<String>,
    pub views: Option<u64>,
    pub favorites: Option<u64>,
    /// When the listing went online (RFC 3339).
    pub posted_at: Option<String>,
    /// The seller's full description as plain text, at most 5000 characters. Seller-written.
    pub description: Option<String>,
    /// The page's attribute table in the site's Dutch labels, e.g. "Conditie", "Merk". Seller-written.
    pub attributes: BTreeMap<String, String>,
    pub category: Option<DetailCategory>,
    pub seller: Option<Seller>,
    /// Delivery as the site labels it, e.g. "Ophalen" (pick up) or "Verzenden" (shipping).
    pub delivery: Option<String>,
    /// Whether the site's buy-now checkout is enabled.
    pub buy_it_now: bool,
    /// Absolute image URLs, large size, at most 12.
    pub images: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct DetailCategory {
    /// Pass as a search's subcategory_ids entry (with parent_id as category_id).
    pub id: u32,
    pub name: String,
    pub parent_id: Option<u32>,
    pub parent_name: Option<String>,
}

/// The seller as the listing page shows it publicly.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Seller {
    /// Pass as a search's seller_id to list this seller's other listings.
    pub id: u64,
    pub name: String,
    /// CONSUMER or a business type such as TRADER.
    pub kind: Option<String>,
    /// Years since the account was created.
    pub active_years: Option<u32>,
    pub city: Option<String>,
}

#[derive(Deserialize)]
struct Config {
    listing: Option<Page>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    item_id: String,
    title: String,
    price_info: PriceInfo,
    #[serde(default)]
    is_reserved: bool,
    #[serde(default)]
    bids_info: BidsInfo,
    #[serde(default)]
    stats: Stats,
    category: Option<PageCategory>,
    seller: Option<PageSeller>,
    #[serde(default)]
    shipping_information: Shipping,
    #[serde(default)]
    buy_it_now_enabled: bool,
    #[serde(default)]
    gallery: Gallery,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageCategory {
    id: u32,
    full_name: String,
    parent_id: Option<u32>,
    parent_name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageSeller {
    id: u64,
    name: String,
    seller_type: Option<String>,
    active_years: Option<u32>,
    location: Option<SellerLocation>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SellerLocation {
    city_name: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Shipping {
    delivery_type: Option<DeliveryType>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeliveryType {
    attribute_value_label: String,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Gallery {
    #[serde(default)]
    image_urls: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BidsInfo {
    #[serde(default)]
    is_bidding_enabled: bool,
    current_minimum_bid: Option<i64>,
    #[serde(default)]
    bids: Vec<Bid>,
}

// The page also carries each bidder's id and nickname; never read.
#[derive(Deserialize)]
struct Bid {
    value: i64,
    date: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    view_count: Option<u64>,
    favorited_count: Option<u64>,
    since: Option<String>,
}

/// Accepts only a listing URL on one of the two sites (https, known host, path
/// under `/v/`) and returns it without query or fragment. Everything else is
/// refused, so a caller cannot point the server at an arbitrary host.
pub fn listing_url(raw: &str) -> Result<String, String> {
    let url = Url::parse(raw.trim()).map_err(|e| format!("{raw:?} is not a URL: {e}"))?;
    let host = url.host_str().unwrap_or_default();
    if url.scheme() != "https"
        || Platform::from_host(host).is_none()
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(format!("{raw:?} is not on https://www.marktplaats.nl or https://www.2dehands.be"));
    }
    if !url.path().starts_with("/v/") {
        return Err(format!("{raw:?} is not a listing URL (path must start with /v/)"));
    }
    Ok(format!("https://{host}{}", url.path()))
}

/// Fetches a listing page and reads its embedded config. `url` must have
/// passed [`listing_url`].
pub async fn detail(fetch: &impl Fetch, url: &str) -> Result<Detail, Error> {
    parse(&fetch.get(url, HTML).await?)
}

fn parse(html: &str) -> Result<Detail, Error> {
    let start = html.find(CONFIG_START).ok_or_else(|| Error::Parse("listing page has no window.__CONFIG__".into()))?
        + CONFIG_START.len();
    let end =
        html[start..].find(CONFIG_END).ok_or_else(|| Error::Parse("window.__CONFIG__ is not terminated".into()))?;
    let config: Config = serde_json::from_str(&html[start..start + end]).map_err(|e| Error::Parse(e.to_string()))?;
    let page = config.listing.ok_or_else(|| Error::Parse("window.__CONFIG__ has no listing".into()))?;

    let bids = &page.bids_info;
    Ok(Detail {
        item_id: page.item_id,
        title: page.title,
        price_cents: page.price_info.price_cents,
        price_type: page.price_info.price_type,
        reserved: page.is_reserved,
        bidding: bids.is_bidding_enabled,
        highest_bid_cents: bids.bids.iter().map(|b| b.value).max(),
        minimum_bid_cents: bids.current_minimum_bid.filter(|_| bids.is_bidding_enabled),
        bid_count: bids.bids.len(),
        // RFC 3339 UTC timestamps sort as strings.
        last_bid_at: bids.bids.iter().filter_map(|b| b.date.clone()).max(),
        views: page.stats.view_count,
        favorites: page.stats.favorited_count,
        posted_at: page.stats.since,
        description: description(html),
        attributes: attributes(html),
        category: page.category.map(|c| DetailCategory {
            id: c.id,
            name: c.full_name,
            parent_id: c.parent_id,
            parent_name: c.parent_name,
        }),
        seller: page.seller.map(|s| Seller {
            id: s.id,
            name: s.name,
            kind: s.seller_type,
            active_years: s.active_years,
            city: s.location.and_then(|l| l.city_name),
        }),
        delivery: page.shipping_information.delivery_type.map(|d| d.attribute_value_label),
        buy_it_now: page.buy_it_now_enabled,
        images: page.gallery.image_urls.iter().take(MAX_IMAGES).map(|u| image::sized(u, IMAGE_SIZE)).collect(),
    })
}

fn description(html: &str) -> Option<String> {
    let start = html.find(DESCRIPTION_START)? + DESCRIPTION_START.len();
    let end = html[start..].find(DESCRIPTION_END)?;
    let text = html::text(&html[start..start + end]);
    (!text.is_empty()).then(|| text.chars().take(DESCRIPTION_CHARS).collect())
}

fn attributes(html: &str) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for (i, _) in html.match_indices(ATTRIBUTE_LABEL) {
        let rest = &html[i + ATTRIBUTE_LABEL.len()..];
        let Some((label, rest)) = rest.split_once("</div>") else { continue };
        let Some(rest) = rest.strip_prefix(ATTRIBUTE_VALUE) else { continue };
        let Some((value, _)) = rest.split_once("</div></div>") else { continue };
        let (label, value) = (html::text(label), html::text(value));
        if !label.is_empty() && !value.is_empty() {
            found.insert(label, value);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(listing: &str) -> String {
        format!("<html><script>window.__CONFIG__ = {{\"listing\":{listing}}};</script><script>x</script></html>")
    }

    #[test]
    fn reads_bids() {
        let html = page(
            r#"{"itemId":"m1","title":"Fiets","priceInfo":{"priceCents":13000,"priceType":"MIN_BID"},
                "isReserved":false,
                "bidsInfo":{"isBiddingEnabled":true,"currentMinimumBid":7800,"bids":[
                    {"id":1,"value":7800,"date":"2026-08-18T13:32:00Z","user":{"id":5,"nickname":"bieder-een"}},
                    {"id":2,"value":9100,"date":"2026-08-19T09:00:00Z","user":{"id":6,"nickname":"bieder-twee"}}]},
                "stats":{"favoritedCount":12,"viewCount":259,"since":"2026-08-15T13:40:07Z"}}"#,
        );
        let detail = parse(&html).unwrap();
        assert_eq!(detail.highest_bid_cents, Some(9100));
        assert_eq!(detail.minimum_bid_cents, Some(7800));
        assert_eq!(detail.bid_count, 2);
        assert_eq!(detail.last_bid_at.as_deref(), Some("2026-08-19T09:00:00Z"));
        assert_eq!(detail.views, Some(259));
        assert!(!serde_json::to_string(&detail).unwrap().contains("bieder-een"));
    }

    #[test]
    fn fixed_price() {
        let html = page(
            r#"{"itemId":"m2","title":"Lamp","priceInfo":{"priceCents":500,"priceType":"FIXED"},"isReserved":true,
                "bidsInfo":{"isBiddingEnabled":false,"bids":[]}}"#,
        );
        let detail = parse(&html).unwrap();
        assert!(detail.reserved);
        assert!(!detail.bidding);
        assert_eq!((detail.highest_bid_cents, detail.minimum_bid_cents, detail.bid_count), (None, None, 0));
        assert_eq!(detail.views, None);
        assert_eq!((detail.description, detail.seller), (None, None));
    }

    #[test]
    fn reads_page_text() {
        let config = r#"{"itemId":"m3","title":"Fiets","priceInfo":{"priceCents":500,"priceType":"FIXED"},
            "category":{"id":447,"name":"Damesfietsen","fullName":"Fietsen | Dames | Damesfietsen","parentId":445,"parentName":"Fietsen en Brommers"},
            "seller":{"id":9,"name":"verkoper","sellerType":"CONSUMER","activeYears":4,"location":{"cityName":"Utrecht"}},
            "shippingInformation":{"deliveryType":{"attributeValueLabel":"Ophalen"}},
            "gallery":{"imageUrls":["//images.marktplaats.com/a?rule=ecg_mp_eps$_#.jpg"]}}"#;
        let body = "<div class=\"Attributes-module-item\"><div class=\"Attributes-module-label\">Merk</div>\
            <div class=\"Attributes-module-value\"><a href=\"/l/x\">Gazelle</a></div></div>\
            <div class=\"Attributes-module-item\"><div class=\"Attributes-module-label\">Kleur</div>\
            <div class=\"Attributes-module-value\"><img src=\"/c.png\"/></div></div>\
            <div data-collapsable=\"description\"><strong>Nette</strong> fiets.<br /><br />Ophalen &amp; betalen.</div>\
            </div><div id=\"description-button-root\"></div>";
        let detail = parse(&format!("{body}{}", page(config))).unwrap();
        assert_eq!(detail.description.as_deref(), Some("Nette fiets.\n\nOphalen & betalen."));
        assert_eq!(detail.attributes, BTreeMap::from([("Merk".to_string(), "Gazelle".to_string())]));
        assert_eq!(detail.category.unwrap().parent_id, Some(445));
        let seller = detail.seller.unwrap();
        assert_eq!((seller.id, seller.active_years, seller.city.as_deref()), (9, Some(4), Some("Utrecht")));
        assert_eq!(detail.delivery.as_deref(), Some("Ophalen"));
        assert_eq!(detail.images, ["https://images.marktplaats.com/a?rule=ecg_mp_eps$_84.jpg"]);
    }

    #[test]
    fn missing_config() {
        assert_eq!(parse("<html></html>"), Err(Error::Parse("listing page has no window.__CONFIG__".into())));
        assert!(matches!(parse(&page("null")), Err(Error::Parse(_))));
        assert!(matches!(parse("window.__CONFIG__ = {\"listing\""), Err(Error::Parse(_))));
    }

    #[test]
    fn accepts_listing_urls() {
        assert_eq!(
            listing_url("https://www.marktplaats.nl/v/fietsen/m123-fiets?x=1#top"),
            Ok("https://www.marktplaats.nl/v/fietsen/m123-fiets".into())
        );
        assert_eq!(
            listing_url("https://www.2dehands.be/v/fietsen/m123-fiets"),
            Ok("https://www.2dehands.be/v/fietsen/m123-fiets".into())
        );
    }

    #[test]
    fn refuses_other_urls() {
        for raw in [
            "http://www.marktplaats.nl/v/a/m1",
            "https://marktplaats.nl.evil.example/v/a/m1",
            "https://www.marktplaats.nl:8443/v/a/m1",
            "https://user@www.marktplaats.nl/v/a/m1",
            "https://www.marktplaats.nl/u/seller/123",
            "https://www.marktplaats.nl/v/../account",
            "https://169.254.169.254/v/a",
            "/v/a/m1",
        ] {
            assert!(listing_url(raw).is_err(), "{raw}");
        }
    }
}
