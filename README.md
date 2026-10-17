# marktplaats-mcp

MCP server for searching second-hand listings on [Marktplaats](https://www.marktplaats.nl) (NL) and [2dehands](https://www.2dehands.be) (BE).

It searches with the filters the sites have, reads a listing in full with its current bids, and works out what something usually costs, so an agent can say whether a price is a good deal. It is read-only: no account, no messages, no bids.

This is an unofficial tool. It is not made or supported by Marktplaats or 2dehands.

## Install

You need Rust 1.88 or newer.

```sh
cargo install --git https://github.com/Servus-Altissimi/marktplaats-mcp
claude mcp add --scope user marktplaats -- ~/.cargo/bin/marktplaats-mcp
```

To have an agent set it up, point it at [`SETUP.md`](SETUP.md).

## Tools

| Tool | |
|---|---|
| `search` | Up to 10 searches at once: postcode and distance, price, category, seller, attributes, age, sorting, free only, no bidding |
| `listing_details` | Up to 20 listings: full description, attributes, seller, delivery, photos, views, and the highest and lowest accepted bid |
| `price_stats` | Asking prices of up to 5 products: lowest, quartiles, median and highest over at most 300 listings each |
| `categories` | Category ids, and the subcategories of one |
| `status` | Whether both sites answer |

Prices are in euro cents. `search` with `facets` also returns the subcategories and attribute values that would narrow it down, with counts.

`price_stats` only knows asking prices, and only counts listings with a fixed one. What things really sold for is not on the site. Narrow the search until it is one product.

If one search or listing fails, the others still come back. Wrong arguments fail the whole call before anything is sent.

## How it reads the sites

- It uses the search API behind the sites' own pages, and the public listing pages. A change on their side can break it.
- It fetches only what a call asks for: one page per listing, one request per 100 search results. Searches are 500 ms apart and listings 300 ms apart, with no retries.
- Its `User-Agent` is that of a normal browser and does not name the tool.
- It does not read `robots.txt`. When this was written, the paths it uses were not disallowed there.
- The names of people who bid are never returned.

## Development

```sh
cargo test                              # offline, against a fake site
cargo test --test live -- --ignored     # against the real sites
```
