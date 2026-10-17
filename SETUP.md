# Setup: marktplaats-mcp

Set this up for me. This is a Rust MCP server that searches Marktplaats and
2dehands. Do the following from the directory this file is in.

## 1. Prerequisites

Rust 1.88 or newer (`cargo`). If missing, install from https://rustup.rs
(`curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`).

## 2. Build and install the binary

```sh
cargo install --path .
```

This puts `marktplaats-mcp` in `~/.cargo/bin`.

## 3. Register it

Add a stdio server to the config of the MCP client I use:

```json
"marktplaats": {
  "command": "marktplaats-mcp"
}
```

Use the full path (`~/.cargo/bin/marktplaats-mcp`, written out) if the client cannot
find the bare name. There is no key or account to fill in.

## 4. Verify

Restart the client and call the `status` tool. It should report that both sites
answer.
