//! Marktplaats and 2dehands search as an MCP server.

mod categories;
mod date;
mod detail;
mod error;
mod fetch;
mod filter;
mod html;
mod image;
mod platform;
mod query;
mod server;
mod stats;

pub use categories::{CATEGORIES, Category};
pub use detail::{Detail, DetailCategory, Seller, detail, listing_url};
pub use error::Error;
pub use fetch::{Fetch, Http};
pub use filter::passes;
pub use platform::Platform;
pub use query::{
    Attribute, CategoryOption, Facet, FacetCategory, FacetValue, Listing, Location, Page, PriceInfo, Query,
    SellerInformation, Sort, search,
};
pub use server::Server;
pub use stats::{Prices, prices};
