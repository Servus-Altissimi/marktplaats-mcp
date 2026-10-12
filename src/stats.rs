use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Serialize;

use crate::Listing;

/// Asking prices across a sample of listings. Percentiles are nearest-rank and
/// cover only FIXED listings priced above zero; every price type is counted.
#[derive(Debug, Clone, Default, PartialEq, Serialize, JsonSchema)]
pub struct Prices {
    /// FIXED listings with a price above zero: the set the percentiles describe.
    pub priced: usize,
    pub min_cents: Option<i64>,
    pub p25_cents: Option<i64>,
    pub median_cents: Option<i64>,
    pub p75_cents: Option<i64>,
    pub max_cents: Option<i64>,
    /// How many sampled listings had each price type (FIXED, MIN_BID, BID, FREE, ...).
    pub by_price_type: BTreeMap<String, usize>,
}

pub fn prices<'a>(listings: impl IntoIterator<Item = &'a Listing>) -> Prices {
    let mut by_price_type = BTreeMap::new();
    let mut cents = Vec::new();
    for listing in listings {
        *by_price_type.entry(listing.price_info.price_type.clone()).or_default() += 1;
        if listing.price_info.price_type == "FIXED"
            && let Some(c) = listing.price_info.price_cents
            && c > 0
        {
            cents.push(c);
        }
    }
    cents.sort_unstable();
    let rank = |p: f64| -> Option<i64> {
        let i = ((p * cents.len() as f64).ceil() as usize).max(1) - 1;
        cents.get(i).copied()
    };
    Prices {
        priced: cents.len(),
        min_cents: cents.first().copied(),
        p25_cents: rank(0.25),
        median_cents: rank(0.5),
        p75_cents: rank(0.75),
        max_cents: cents.last().copied(),
        by_price_type,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::query::listing;

    #[test]
    fn nearest_rank() {
        let sample: Vec<Listing> =
            [400, 100, 300, 200, 500, 600, 700, 800].into_iter().map(|c| listing("FIXED", Some(c))).collect();
        let p = prices(&sample);
        assert_eq!(
            (p.priced, p.min_cents, p.p25_cents, p.median_cents, p.p75_cents, p.max_cents),
            (8, Some(100), Some(200), Some(400), Some(600), Some(800))
        );
    }

    #[test]
    fn counts_only_fixed() {
        let sample = [
            listing("FIXED", Some(1000)),
            listing("FIXED", Some(0)),
            listing("MIN_BID", Some(50)),
            listing("FREE", None),
            listing("SEE_DESCRIPTION", None),
        ];
        let p = prices(&sample);
        assert_eq!(p.priced, 1);
        assert_eq!(p.median_cents, Some(1000));
        assert_eq!(p.by_price_type["FIXED"], 2);
        assert_eq!(p.by_price_type.values().sum::<usize>(), 5);
    }

    #[test]
    fn empty() {
        assert_eq!(prices([]), Prices::default());
    }
}
