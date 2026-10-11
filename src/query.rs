use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use urlencoding::encode;

use crate::{CATEGORIES, Error, Fetch, Platform, fetch::JSON};

pub const MAX_LIMIT: u32 = 100;
const DEFAULT_LIMIT: u32 = 30;
// Results stop somewhere past offset ~2500 although the total says more exist.
pub const MAX_OFFSET: u32 = 2500;
const DEFAULT_DISTANCE_KM: u32 = 8;
const MAX_DISTANCE_KM: u32 = 250;
const MAX_ATTRIBUTES: usize = 10;
const MAX_SUBCATEGORIES: usize = 10;
const MAX_QUERY_CHARS: usize = 200;

/// One search on one site.
#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Query {
    /// Search words, as typed in the site's search box. May be empty when category_id or seller_id is given.
    #[serde(default)]
    #[schemars(length(max = 200))]
    pub query: String,
    /// Site to search. Default marktplaats.
    #[serde(default)]
    pub platform: Platform,
    /// Centre of a distance search: "1234AB" on marktplaats, "1000" on 2dehands. Omit to search the whole country.
    pub postcode: Option<String>,
    /// Radius around `postcode` in km, 1 to 250. Default 8 when a postcode is given; needs a postcode.
    #[schemars(range(min = 1, max = 250))]
    pub distance_km: Option<u32>,
    /// Lowest asking price in whole euros, at least 1. Drops free listings.
    #[schemars(range(min = 1))]
    pub min_price: Option<u32>,
    /// Highest asking price in whole euros, at least 1. Auction listings are not capped by their current bid; use listing_details for bids.
    #[schemars(range(min = 1))]
    pub max_price: Option<u32>,
    /// Only listings offered for free.
    #[serde(default)]
    pub only_free: bool,
    /// Drop auction listings (BID, FAST_BID).
    #[serde(default)]
    pub exclude_bidding: bool,
    /// Drop listings with a minimum bid (MIN_BID).
    #[serde(default)]
    pub exclude_minimum_price: bool,
    /// Top-level category id from the `categories` tool.
    pub category_id: Option<u32>,
    /// Subcategory ids under category_id (from `categories` with parent_id, or from facets), at most 10; any of them matches. Needs category_id.
    #[serde(default)]
    #[schemars(length(max = 10))]
    pub subcategory_ids: Vec<u32>,
    /// Only this seller's listings; the id comes from a listing's `seller.id`.
    pub seller_id: Option<u64>,
    /// Attribute filters in the site's Dutch labels, e.g. {"key": "condition", "value": "Nieuw"}. At most 10.
    #[serde(default)]
    #[schemars(length(max = 10))]
    pub attributes: Vec<Attribute>,
    /// Only listings posted at most this many days ago.
    pub days_since_upload: Option<u32>,
    /// Result order. Default relevance.
    #[serde(default)]
    pub sort: Sort,
    /// Page size, clamped to 1..100. Default 30.
    #[schemars(range(min = 1, max = 100))]
    pub limit: Option<u32>,
    /// Page start, 0 to 2500. Default 0.
    #[serde(default)]
    #[schemars(range(max = 2500))]
    pub offset: u32,
    /// Also return the site's refinements for this query: subcategories and attribute values with match counts.
    #[serde(default)]
    pub facets: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Sort {
    /// The site's own ranking.
    #[default]
    Relevance,
    /// Most recently posted first.
    Newest,
    /// Cheapest first.
    PriceLow,
    /// Most expensive first.
    PriceHigh,
    /// Closest first; needs a postcode.
    Distance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Attribute {
    pub key: String,
    pub value: String,
}

/// One page of the search API's response.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    // Required: a rejected request answers 200 with `{"code":"Bad Request"}` and no listings.
    pub listings: Vec<Listing>,
    #[serde(default)]
    pub total_result_count: u64,
    #[serde(default)]
    pub facets: Vec<Facet>,
    /// The category tree under the searched top-level category.
    #[serde(default)]
    pub search_category_options: Vec<CategoryOption>,
}

/// A refinement the site offers for the current search.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Facet {
    pub key: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub label: Option<String>,
    #[serde(default)]
    pub categories: Vec<FacetCategory>,
    #[serde(default)]
    pub attribute_group: Vec<FacetValue>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FacetCategory {
    pub id: u32,
    pub label: String,
    pub parent_id: Option<u32>,
    pub histogram_count: Option<u64>,
    #[serde(default)]
    pub selected: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FacetValue {
    pub attribute_value_key: String,
    pub histogram_count: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryOption {
    pub id: u32,
    pub full_name: String,
    pub parent_id: Option<u32>,
}

/// A listing as the search API returns it.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    pub item_id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub price_info: PriceInfo,
    #[serde(default)]
    pub location: Location,
    /// Dutch display text: "Vandaag", "Gisteren", "8 okt 26".
    #[serde(default)]
    pub date: String,
    pub vip_url: String,
    #[serde(default)]
    pub image_urls: Vec<String>,
    #[serde(default)]
    pub attributes: Vec<Attribute>,
    /// "NONE" for organic results, e.g. "DAGTOPPER" for a paid placement.
    #[serde(default)]
    pub priority_product: Option<String>,
    pub category_id: Option<u32>,
    pub seller_information: Option<SellerInformation>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SellerInformation {
    pub seller_id: u64,
    pub seller_name: String,
    #[serde(default)]
    pub is_verified: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceInfo {
    pub price_cents: Option<i64>,
    #[serde(default)]
    pub price_type: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Location {
    pub city_name: Option<String>,
    /// -1000 when the search had no postcode.
    pub distance_meters: Option<i64>,
}

impl Listing {
    pub fn is_bidding(&self) -> bool {
        matches!(self.price_info.price_type.as_str(), "BID" | "FAST_BID")
    }

    pub fn is_free(&self) -> bool {
        let kind = self.price_info.price_type.as_str();
        kind == "FREE"
            || (self.price_info.price_cents == Some(0)
                && !self.is_bidding()
                && !matches!(kind, "SEE_DESCRIPTION" | "MIN_BID" | "NOTK" | "SWAP"))
    }
}

impl Query {
    /// Validates every field and normalises the postcode, collecting all
    /// problems instead of stopping at the first.
    pub fn checked(mut self) -> Result<Query, Vec<String>> {
        let mut problems = Vec::new();
        self.query = self.query.trim().to_string();
        if self.query.is_empty() && self.category_id.is_none() && self.seller_id.is_none() {
            problems.push("query: must not be empty without a category_id or seller_id".to_string());
        } else if self.query.chars().count() > MAX_QUERY_CHARS {
            problems.push(format!("query: at most {MAX_QUERY_CHARS} characters"));
        }
        match &self.postcode {
            Some(raw) => match self.platform.postcode(raw) {
                Ok(code) => self.postcode = Some(code),
                Err(e) => problems.push(format!("postcode: {e}")),
            },
            None => {
                if self.distance_km.is_some() {
                    problems.push("distance_km: needs a postcode".to_string());
                }
                if self.sort == Sort::Distance {
                    problems.push("sort: distance needs a postcode".to_string());
                }
            }
        }
        if let Some(km) = self.distance_km
            && !(1..=MAX_DISTANCE_KM).contains(&km)
        {
            problems.push(format!("distance_km: must be 1 to {MAX_DISTANCE_KM}"));
        }
        if self.max_price == Some(0) {
            problems.push("max_price: must be at least 1; use only_free for free listings".to_string());
        }
        if self.min_price == Some(0) {
            problems.push("min_price: must be at least 1; leave it out for no lower bound".to_string());
        }
        if let (Some(min), Some(max)) = (self.min_price, self.max_price)
            && min > max
        {
            problems.push(format!("min_price: {min} is above max_price {max}"));
        }
        if self.only_free && self.min_price.is_some() {
            problems.push("min_price: cannot combine with only_free".to_string());
        }
        if let Some(id) = self.category_id
            && !CATEGORIES.iter().any(|c| c.id == id)
        {
            problems.push(format!("category_id: {id} is not a top-level category; see the categories tool"));
        }
        if !self.subcategory_ids.is_empty() && self.category_id.is_none() {
            problems.push("subcategory_ids: needs category_id (the subcategories' parent)".to_string());
        }
        if self.subcategory_ids.len() > MAX_SUBCATEGORIES {
            problems.push(format!("subcategory_ids: at most {MAX_SUBCATEGORIES}"));
        }
        if self.attributes.len() > MAX_ATTRIBUTES {
            problems.push(format!("attributes: at most {MAX_ATTRIBUTES}"));
        }
        if self.attributes.iter().any(|a| a.key.trim().is_empty() || a.value.trim().is_empty()) {
            problems.push("attributes: key and value must not be empty".to_string());
        }
        if self.offset > MAX_OFFSET {
            problems.push(format!(
                "offset: at most {MAX_OFFSET}; the site returns nothing deeper, narrow the query instead"
            ));
        }
        if problems.is_empty() { Ok(self) } else { Err(problems) }
    }

    pub fn limit(&self) -> u32 {
        self.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT)
    }

    /// The search API URL. Uses the forms the API honours; `priceFrom`/`priceTo`,
    /// `attribute[key]=value` and `l2CategoryId` are silently ignored by it, and
    /// an empty `query=` is rejected.
    pub fn url(&self) -> String {
        let mut url =
            format!("https://{}/lrp/api/search?limit={}&offset={}", self.platform.host(), self.limit(), self.offset);
        if !self.query.is_empty() {
            url.push_str(&format!("&query={}", encode(&self.query)));
        }
        if let Some(postcode) = &self.postcode {
            let km = self.distance_km.unwrap_or(DEFAULT_DISTANCE_KM);
            url.push_str(&format!("&postcode={}&distanceMeters={}", encode(postcode), km * 1000));
        }
        if let Some(id) = self.category_id {
            url.push_str(&format!("&l1CategoryId={id}"));
        }
        for id in &self.subcategory_ids {
            url.push_str(&format!("&l2CategoryIds%5B%5D={id}"));
        }
        if let Some(id) = self.seller_id {
            url.push_str(&format!("&sellerIds%5B%5D={id}"));
        }
        if !self.only_free && (self.min_price.is_some() || self.max_price.is_some()) {
            let cents = |euros: Option<u32>| euros.map(|e| (u64::from(e) * 100).to_string());
            let from = cents(self.min_price).unwrap_or_else(|| "0".into());
            let to = cents(self.max_price).unwrap_or_default();
            url.push_str(&format!("&attributeRanges%5B%5D=PriceCents%3A{from}%3A{to}"));
        }
        for attr in &self.attributes {
            url.push_str(&format!("&attributesByKey%5B%5D={}%3A{}", encode(&attr.key), encode(&attr.value)));
        }
        if let Some(since) = self.offered_since() {
            url.push_str(&format!("&attributesByKey%5B%5D=offeredSince%3A{}", encode(since)));
        }
        let order = match self.sort {
            Sort::Relevance => None,
            Sort::Newest => Some(("SORT_INDEX", "DECREASING")),
            Sort::PriceLow => Some(("PRICE", "INCREASING")),
            Sort::PriceHigh => Some(("PRICE", "DECREASING")),
            Sort::Distance => Some(("LOCATION", "INCREASING")),
        };
        if let Some((by, direction)) = order {
            url.push_str(&format!("&sortBy={by}&sortOrder={direction}"));
        }
        url
    }

    /// The site's own age filter, the narrowest one covering `days_since_upload`;
    /// [`crate::passes`] trims the rest by date.
    fn offered_since(&self) -> Option<&'static str> {
        match self.days_since_upload? {
            0 => Some("Vandaag"),
            1 => Some("Gisteren"),
            2..=7 => Some("Een week"),
            _ => None,
        }
    }
}

/// Runs one search page. The query must have passed [`Query::checked`].
pub async fn search(fetch: &impl Fetch, query: &Query) -> Result<Page, Error> {
    let body = fetch.get(&query.url(), JSON).await?;
    let mut page: Page = serde_json::from_str(&body).map_err(|e| Error::Parse(e.to_string()))?;
    // Below about 30 the site pads the page with extra listings beyond `limit`.
    page.listings.truncate(query.limit() as usize);
    Ok(page)
}

/// A listing with nothing but a price.
#[cfg(test)]
pub(crate) fn listing(kind: &str, cents: Option<i64>) -> Listing {
    Listing {
        item_id: "m1".into(),
        title: "t".into(),
        description: String::new(),
        price_info: PriceInfo { price_cents: cents, price_type: kind.into() },
        location: Location::default(),
        date: String::new(),
        vip_url: "/v/a/b/m1".into(),
        image_urls: vec![],
        attributes: vec![],
        priority_product: None,
        category_id: None,
        seller_information: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(text: &str) -> Query {
        Query { query: text.into(), ..Default::default() }
    }

    #[test]
    fn default_url() {
        assert_eq!(
            query("fiets bak").url(),
            "https://www.marktplaats.nl/lrp/api/search?limit=30&offset=0&query=fiets%20bak"
        );
    }

    #[test]
    fn all_filters() {
        let q = Query {
            postcode: Some("1000".into()),
            platform: Platform::Tweedehands,
            distance_km: Some(3),
            max_price: Some(25),
            category_id: Some(445),
            subcategory_ids: vec![451, 447],
            seller_id: Some(123456),
            attributes: vec![Attribute { key: "condition".into(), value: "Zo goed als nieuw".into() }],
            days_since_upload: Some(3),
            sort: Sort::Distance,
            limit: Some(500),
            offset: 100,
            ..query("x")
        };
        assert_eq!(
            q.url(),
            "https://www.2dehands.be/lrp/api/search?limit=100&offset=100&query=x\
             &postcode=1000&distanceMeters=3000&l1CategoryId=445\
             &l2CategoryIds%5B%5D=451&l2CategoryIds%5B%5D=447&sellerIds%5B%5D=123456\
             &attributeRanges%5B%5D=PriceCents%3A0%3A2500\
             &attributesByKey%5B%5D=condition%3AZo%20goed%20als%20nieuw\
             &attributesByKey%5B%5D=offeredSince%3AEen%20week\
             &sortBy=LOCATION&sortOrder=INCREASING"
        );
    }

    #[test]
    fn price_range() {
        let min = Query { min_price: Some(30), ..query("x") };
        assert!(min.url().ends_with("&attributeRanges%5B%5D=PriceCents%3A3000%3A"));
        let both = Query { max_price: Some(40), ..min };
        assert!(both.url().ends_with("&attributeRanges%5B%5D=PriceCents%3A3000%3A4000"));
    }

    #[test]
    fn omits_empty_query() {
        let q = Query { category_id: Some(445), ..Default::default() };
        assert_eq!(q.url(), "https://www.marktplaats.nl/lrp/api/search?limit=30&offset=0&l1CategoryId=445");
    }

    #[test]
    fn age_maps_to_site_filter() {
        let since = |days| Query { days_since_upload: Some(days), ..query("x") }.offered_since();
        assert_eq!(
            [since(0), since(1), since(2), since(7), since(8)],
            [Some("Vandaag"), Some("Gisteren"), Some("Een week"), Some("Een week"), None]
        );
    }

    #[test]
    fn only_free_skips_price() {
        let q = Query { max_price: Some(25), only_free: true, ..query("x") };
        assert!(!q.url().contains("PriceCents"));
    }

    #[test]
    fn clamps_limit() {
        assert_eq!(Query { limit: Some(0), ..query("x") }.limit(), 1);
        assert_eq!(Query { limit: Some(101), ..query("x") }.limit(), 100);
    }

    #[test]
    fn checked_normalises() {
        let q = Query { query: "  fiets ".into(), postcode: Some("1012 js".into()), ..Default::default() };
        let q = q.checked().unwrap();
        assert_eq!(q.query, "fiets");
        assert_eq!(q.postcode.as_deref(), Some("1012JS"));
        assert!(q.url().contains("&postcode=1012JS&distanceMeters=8000"));
    }

    #[test]
    fn checked_lists_every_problem() {
        let q = Query {
            query: " ".into(),
            distance_km: Some(500),
            sort: Sort::Distance,
            max_price: Some(0),
            category_id: Some(7),
            attributes: vec![Attribute { key: "".into(), value: "x".into() }],
            offset: 2501,
            ..Default::default()
        };
        let problems = q.checked().unwrap_err();
        let fields: Vec<&str> = problems.iter().map(|p| p.split(':').next().unwrap()).collect();
        assert_eq!(fields, ["distance_km", "sort", "distance_km", "max_price", "category_id", "attributes", "offset"]);
    }

    #[test]
    fn checked_price_and_scope() {
        let q = Query { min_price: Some(50), max_price: Some(20), subcategory_ids: vec![451], ..Default::default() };
        let problems = q.checked().unwrap_err();
        assert_eq!(
            problems,
            [
                "query: must not be empty without a category_id or seller_id",
                "min_price: 50 is above max_price 20",
                "subcategory_ids: needs category_id (the subcategories' parent)",
            ]
        );
        let seller = Query { seller_id: Some(9), ..Default::default() };
        assert!(seller.checked().is_ok());
        let free = Query { only_free: true, min_price: Some(1), ..query("x") };
        assert_eq!(free.checked().unwrap_err(), ["min_price: cannot combine with only_free"]);
    }

    #[test]
    fn free_detection() {
        assert!(listing("FREE", None).is_free());
        assert!(listing("FIXED", Some(0)).is_free());
        assert!(!listing("MIN_BID", Some(0)).is_free());
        assert!(!listing("FAST_BID", Some(0)).is_free());
        assert!(!listing("FIXED", Some(100)).is_free());
    }
}
