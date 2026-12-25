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

`parse_file` memory-maps the export. The parser scans for message boundaries and borrows multiline spans directly from the input. It recognizes common bracketed timestamps without regex captures and falls back to regexes for other formats. Rayon workers extract messages in order and build timestamps immediately when the date order is known. Debug mode stays sequential.

## Benchmarks

On an 8.75 MiB WhatsApp export, both libraries returned 154,582 messages in every variant. The slowest measured speedup was **18.67×** against [`whatsapp-chat-parser`](https://github.com/Pustur/whatsapp-chat-parser) 4.0.2.

### Results

| Variant | wc-parser 0.3.0 | JavaScript 4.0.2 | Median speedup |
|---|---:|---:|---:|
| Default | 9.23 ms | 178.86 ms | 19.39× |
| `daysFirst=true` | 8.94 ms | 166.83 ms | 18.69× |
| `daysFirst=true` + `parseAttachments` | 9.30 ms | 185.78 ms | 19.51× |

### Methodology

We ran each variant three times with release Rust builds and Node.js 26.15.1. Each process reads the export once and parses it 20 times. Times are medians of wall time divided by 20, including startup and file I/O. Speedups are medians of paired ratios. Results depend on hardware and export format.

### Reproduce

Runner sources and the full `hyperfine` command are in [`benches/compare/`](benches/compare/README.md). Supply your own export at `benches/compare/_chat.txt`. For `cargo bench --bench parse`, place the export at `_chat.txt` in the repository root instead.


## Usage

Add this to your `Cargo.toml`:

```toml
[dependencies]
wc-parser = "0.3.0"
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

### Timestamp validation

`parse_string` rejects an invalid timestamp in a recognized message header. The error identifies the first failing message (counting from 1, not physical lines) without quoting its contents. `parse_file` returns `InvalidData` for these errors or invalid UTF-8. Non-header lines are still continuations or ignored preamble.

Timestamp digits must be ASCII. Hours are 1–12 with AM/PM and 0–23 otherwise; absent seconds mean zero. `days_first` overrides automatic ordering of the two non-year fields. Detection still uses the whole export and falls back to day-first on a tie, even with a leading year. An impossible date under the selected order is an error, not a reason to swap that row.

For pre-aggregated records use `parser::try_parse_messages`. The legacy `parser::parse_messages` keeps its `Vec` return type; on error it reports the failure to stderr and returns an empty vector, never partial results.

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
