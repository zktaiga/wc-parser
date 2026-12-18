# Cross-library benchmark

Compares `wc-parser` to [`whatsapp-chat-parser`](https://github.com/Pustur/whatsapp-chat-parser) on the same input. For the published measurements, we verified the original private export's checksum and message count. Use the same runners with [hyperfine](https://github.com/sharkdp/hyperfine) below for your own export.

## Layout

- `bench_runner.rs` — Rust CLI wrapper around `wc_parser::parse_string`. Registered as `[[example]] bench_runner` in the parent crate; build with `cargo build --release --example bench_runner`.
- `runner-js/` — Node CLI wrapper around `whatsapp-chat-parser.parseString`. Stand-alone npm package with its own `package.json`.

Both wrappers read the chat file once and loop the parse call `iters` times per process, so process startup is amortised away. They print only a one-line summary on stderr (iteration count + total messages parsed) to avoid I/O noise in the wall-clock measurement.

## Prerequisites

- `hyperfine` — `cargo install hyperfine`
- Node.js (tested on v25; 18+ should work)
- Your own WhatsApp export saved as `_chat.txt` in this directory (not committed)

## Setup

From the repository root:

```sh
# Build the Rust runner (release profile)
cargo build --release --example bench_runner

# Install the JS runner's deps
( cd benches/compare/runner-js && npm install )
```

## Run

From this directory (`benches/compare`):

```sh
CHAT=./_chat.txt
ITERS=20
RUST_BIN=../../target/release/examples/bench_runner
JS_RUNNER=./runner-js/runner.mjs

for variant in default days_first days_first_attach; do
  hyperfine \
    --warmup 2 --runs 10 --shell=none \
    --command-name "wc-parser [$variant]"            "$RUST_BIN $CHAT $ITERS $variant" \
    --command-name "whatsapp-chat-parser [$variant]" "node $JS_RUNNER $CHAT $ITERS $variant"
done
```

The per-parse cost is `(hyperfine mean) / ITERS`.

## Fairness notes

- Both libraries produce the same message count on the same input — verified by comparing the `total_msgs=` stderr summaries between the two runners before timing.
- Option names are mapped so each variant exercises the equivalent code path: Rust `ParseStringOptions { days_first, parse_attachments, .. }` ↔ JS `{ daysFirst, parseAttachments }`.
- The Rust runner uses `std::hint::black_box` on the input and the result; the JS runner assigns the result to a `globalThis` property — both to deter dead-code elimination.
- Rust is built with the default `release` profile; no `lto`/`codegen-units` tuning.
