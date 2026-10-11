//! Marktplaats and 2dehands search as an MCP server.

mod categories;
mod date;
mod error;
mod fetch;
mod filter;
mod platform;
mod query;

pub use categories::{CATEGORIES, Category};
pub use error::Error;
pub use fetch::{Fetch, Http};
pub use filter::passes;
pub use platform::Platform;
pub use query::{
    Attribute, CategoryOption, Facet, FacetCategory, FacetValue, Listing, Location, Page, PriceInfo, Query,
    SellerInformation, Sort, search,
};
