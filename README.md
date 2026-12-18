# wc-parser
[![Rust build & test](https://github.com/zktaiga/wc-parser/actions/workflows/rust.yml/badge.svg)](https://github.com/zktaiga/wc-parser/actions/workflows/rust.yml)

A decently fast Rust library for parsing WhatsApp chat exports.

## Features

- Parse WhatsApp chat exports into structured data
- Support for multiple date and time formats
- Automatic detection of date format (day/month vs month/day)
- Optional attachment parsing
- System message detection
- Multiline message support

## Performance & Optimisations

- **Memory-mapped I/O.** `parse_file` memory-maps the export with `memmap2` and passes a `&str` view straight into the parser. The contents are never copied into a `String`, so peak RSS stays roughly flat on multi-gigabyte inputs.
- **Cow-based zero-copy pipeline.** `parse_lines` holds each line as `Cow::Borrowed(&str)` and only promotes to `Cow::Owned` when multi-line merging joins a continuation line onto it. `strip_rtl_and_trim_cow` likewise stays borrowed when the line has no RTL marks and no surrounding whitespace. The first real allocation is the `Message` struct.
- **One-time regex compilation.** `REGEX_USER`, `REGEX_SYSTEM`, and `REGEX_ATTACHMENT` sit inside `std::sync::LazyLock`: compiled on first call, reused thereafter.
- **Data-parallel extraction.** Regex capture extraction runs across CPU cores via `rayon`'s `into_par_iter`. Final `chrono::DateTime` construction runs sequentially over the resulting `Vec`.
- **Integer-first datetime parsing.** Date and time fields are parsed into `u32`/`i32` directly from the regex captures and fed once each to `NaiveDate::from_ymd_opt` / `NaiveTime::from_hms_opt`. chrono's format-string parser is bypassed.
- **Cached day-first detection.** Day-first vs month-first detection runs once after extraction, using a three-stage fallback: `check_above_12`, then `check_decreasing`, then `change_frequency_analysis` (in `src/datetime.rs`). The chosen orientation is applied uniformly when building each `Message`.
- **Opt-in attachment parsing.** `REGEX_ATTACHMENT` is only evaluated when `parse_attachments = true`; default calls skip it.
- **Opt-in debug logging.** Debug mode takes a separate, sequential path so log lines stay in order, and is off by default.


## Benchmarks

On the same input, `wc-parser` parses a real-world WhatsApp export roughly **4× faster** than the reference JavaScript library [`whatsapp-chat-parser`](https://github.com/Pustur/whatsapp-chat-parser) (v4.0.2).

**Input:** an 8.75 MiB real-world WhatsApp export that parses to 154,582 messages. Both libraries produce the same message count on this input under each option combination.

### Results

Wall time per `hyperfine` invocation (lower is better). Each invocation parses the file 20 times internally, so per-parse cost is `mean / 20`.

| Variant                              | wc-parser 0.2.0 (Rust)  | whatsapp-chat-parser 4.0.2 (Node) | Speedup          |
|--------------------------------------|-------------------------|-----------------------------------|------------------|
| default                              | **858.7 ms ± 11.6 ms**  | 3.617 s ± 0.069 s                 | **4.21× ± 0.10** |
| `daysFirst=true`                     | **791.3 ms ± 20.0 ms**  | 3.254 s ± 0.052 s                 | **4.11× ± 0.12** |
| `daysFirst=true` + `parseAttachments`| **829.4 ms ± 10.5 ms**  | 3.508 s ± 0.072 s                 | **4.23× ± 0.10** |

Per-parse means: `wc-parser` ≈ 40–43 ms, `whatsapp-chat-parser` ≈ 163–181 ms.

### Methodology

- Tool: [`hyperfine`](https://github.com/sharkdp/hyperfine) 1.20 — 2 warmup runs + 10 measurement runs per command, `--shell=none`.
- Each run invokes a thin CLI wrapper (one per library) that reads the file once and loops the parse call 20 times, so process startup (~40 ms on Node, ~1 ms on Rust) is <1% of the measured wall time.
- Options are mapped so each variant exercises the same code path on both sides: Rust `ParseStringOptions { days_first, parse_attachments, .. }` ↔ JS `{ daysFirst, parseAttachments }`.
- Wrappers suppress stdout (one-line summary on stderr only) to avoid I/O noise, and defeat dead-code elimination via `std::hint::black_box` (Rust) and a `globalThis` sink (Node).

### Reproduce

Runner sources and the full `hyperfine` command are in [`benches/compare/`](benches/compare/README.md). Supply your own export at `benches/compare/_chat.txt`. For `cargo bench --bench parse`, place the export at `_chat.txt` in the repository root instead.


## Usage

Add this to your `Cargo.toml`:

```toml
[dependencies]
wc-parser = "0.2.0"
```

### Basic Usage

```rust
use wc_parser::parse_string;

fn main() {
    let chat_content = r#"
06/03/2017, 00:45 - Sample User: This is a test message
08/05/2017, 01:48 - TestBot: Hey I'm a test too!
09/04/2017, 01:50 - +410123456789: How are you?
Is everything alright?
"#;

    let messages = parse_string(chat_content, None).unwrap();
    
    for message in messages {
        println!("Date: {}", message.date);
        if let Some(author) = message.author {
            println!("Author: {}", author);
        } else {
            println!("System message");
        }
        println!("Message: {}", message.message);
        println!("---");
    }
}
```

### Advanced Usage with Options

```rust
use wc_parser::{parse_string, models::ParseStringOptions};

let options = ParseStringOptions {
    days_first: Some(true),   // Specify date format
    parse_attachments: true,  // Parse attachment information
    debug: false,             // Enable verbose debug logging
};

let messages = parse_string(chat_content, Some(options)).unwrap();
```

## Message Structure

Each parsed message contains:

```rust
// Located in `src/models.rs`
pub struct Message {
    // Located in `src/models.rs`
    // Located in `src/models.rs`

    pub date: DateTime<Utc>,           // Date and time of the message
    pub author: Option<String>,        // Author name (None for system messages)
    pub message: String,               // Message content
    pub attachment: Option<Attachment>, // Attachment info (if parse_attachments is enabled)
}
```

## Supported Formats

This library supports various WhatsApp chat export formats including:

- Different date formats (DD/MM/YYYY, MM/DD/YYYY, YYYY/MM/DD, etc.)
- 12-hour and 24-hour time formats
- Various separators and punctuation
- Unicode characters and directional marks
- System messages and notifications
