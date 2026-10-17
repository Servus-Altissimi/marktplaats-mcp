# Notes for agents

To install the server for someone, follow `SETUP.md`. This file is for changing it.

- `src/server.rs` has the tools, the argument checks and the output types.
  `src/query.rs` builds search URLs and holds the API types, `src/detail.rs` reads
  listing pages, `src/filter.rs` does what the API cannot filter itself.
- `Fetch` in `src/fetch.rs` is the only network call. Tests swap in a fake.
- The API ignores parameters it does not know instead of rejecting them. Prove a new
  filter in `tests/live.rs`, a 200 says nothing.
- An empty `query=` is rejected by the site, so it is left out of the URL.
- Listing URLs from a caller go through `listing_url`. Never fetch one that did not.
- Never return who placed a bid. The page has the names, the code does not read them.
- Every tool needs a test: `registration` in `tests/tools.rs` checks the list.
- Fixtures copy the shape of the real pages with made-up people and listings. Keep
  real ones out.

Before you are done:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```
