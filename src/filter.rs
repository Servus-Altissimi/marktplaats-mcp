use chrono::NaiveDate;

use crate::{Listing, Query, date};

/// Whether a listing passes the filters the search API cannot apply itself:
/// reserved, exact age, free-only, bidding and minimum-bid exclusion, and the
/// price range as a second guard. A listing whose date cannot be read is kept.
pub fn passes(listing: &Listing, query: &Query, today: NaiveDate) -> bool {
    let kind = listing.price_info.price_type.as_str();
    if kind == "RESERVED" {
        return false;
    }
    if let Some(max_days) = query.days_since_upload
        && let Some(posted) = date::parse(&listing.date, today)
        && (today - posted).num_days() > i64::from(max_days)
    {
        return false;
    }
    let bidding = listing.is_bidding();
    if bidding && query.exclude_bidding {
        return false;
    }
    // Before the price check: MIN_BID listings always carry priceCents.
    if kind == "MIN_BID" && query.exclude_minimum_price {
        return false;
    }
    if listing.is_free() {
        return query.min_price.is_none();
    }
    if query.only_free {
        return false;
    }
    if bidding {
        return true;
    }
    let Some(cents) = listing.price_info.price_cents else {
        return true;
    };
    query.min_price.is_none_or(|min| cents >= i64::from(min) * 100)
        && query.max_price.is_none_or(|max| cents <= i64::from(max) * 100)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::query::listing;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 10, 11).unwrap()
    }

    fn query() -> Query {
        Query { query: "x".into(), ..Default::default() }
    }

    #[test]
    fn rejects_reserved() {
        assert!(!passes(&listing("RESERVED", Some(100)), &query(), today()));
    }

    #[test]
    fn caps_price() {
        let q = Query { max_price: Some(20), ..query() };
        assert!(passes(&listing("FIXED", Some(2000)), &q, today()));
        assert!(!passes(&listing("FIXED", Some(2001)), &q, today()));
        assert!(!passes(&listing("MIN_BID", Some(2500)), &q, today()));
    }

    #[test]
    fn floors_price() {
        let q = Query { min_price: Some(20), ..query() };
        assert!(passes(&listing("FIXED", Some(2000)), &q, today()));
        assert!(!passes(&listing("FIXED", Some(1999)), &q, today()));
        assert!(!passes(&listing("FREE", None), &q, today()));
        assert!(passes(&listing("SEE_DESCRIPTION", None), &q, today()));
    }

    #[test]
    fn excludes_min_bid_with_price() {
        let q = Query { exclude_minimum_price: true, ..query() };
        assert!(!passes(&listing("MIN_BID", Some(13000)), &q, today()));
        assert!(passes(&listing("FIXED", Some(13000)), &q, today()));
    }

    #[test]
    fn excludes_bidding() {
        let q = Query { exclude_bidding: true, ..query() };
        assert!(!passes(&listing("FAST_BID", Some(0)), &q, today()));
        assert!(passes(&listing("FAST_BID", Some(0)), &query(), today()));
    }

    #[test]
    fn only_free() {
        let q = Query { only_free: true, ..query() };
        assert!(passes(&listing("FREE", None), &q, today()));
        assert!(passes(&listing("FIXED", Some(0)), &q, today()));
        assert!(!passes(&listing("FIXED", Some(100)), &q, today()));
        assert!(!passes(&listing("BID", None), &q, today()));
        assert!(!passes(&listing("SEE_DESCRIPTION", None), &q, today()));
    }

    #[test]
    fn filters_age() {
        let q = Query { days_since_upload: Some(2), ..query() };
        let mut old = listing("FIXED", Some(100));
        old.date = "8 okt 26".into();
        assert!(!passes(&old, &q, today()));
        old.date = "Eergisteren".into();
        assert!(passes(&old, &q, today()));
        old.date = "unknown".into();
        assert!(passes(&old, &q, today()));
    }
}
