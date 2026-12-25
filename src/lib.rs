
pub mod datetime;
pub mod parser;
pub mod models;

use crate::parser::{make_array_of_messages_with_debug, parse_lines, try_parse_messages};
use crate::models::{Message, ParseStringOptions};

use std::fs::File;
use std::io::Result as IoResult;
use std::path::Path;
use memmap2::Mmap;

/// Parse a chat, reporting the first invalid recognized timestamp by one-based message number.
pub fn parse_string(s: &str, options: Option<ParseStringOptions>) -> Result<Vec<Message>, String> {
    let opts = options.unwrap_or_default();

    if opts.debug {
        let lines: Vec<&str> = s.split('\n').collect();
        println!("🔍 DEBUG: parse_string called with {} bytes", s.len());
        println!("🔍 DEBUG: Split into {} lines", lines.len());
        println!("🔍 DEBUG: Options: {:?}", opts);
        println!("🔍 DEBUG: =====================================");
        let raw = make_array_of_messages_with_debug(&lines, true);
        try_parse_messages(&raw, &opts)
    } else {
        parse_lines(s, &opts)
    }
}

/// Convenience helper that memory-maps a chat export file and parses it without
/// copying its contents into an intermediate `String`.
///
/// This keeps peak memory low (the OS brings pages in on demand) and can be
/// noticeably faster on very large exports.
/// Invalid UTF-8 or an invalid message timestamp returns [`std::io::ErrorKind::InvalidData`].
pub fn parse_file<P: AsRef<Path>>(path: P, options: Option<ParseStringOptions>) -> IoResult<Vec<Message>> {
    let file = File::open(path)?;
    let mmap = unsafe { Mmap::map(&file)? };
    let text = std::str::from_utf8(&mmap)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    parse_string(text, options).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}
