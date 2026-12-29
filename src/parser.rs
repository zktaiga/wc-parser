use crate::datetime::{apply_ampm, days_before_months, normalize_ampm, order_date_components, parse_time_components};
use crate::models::{Attachment, Message, ParseStringOptions, RawMessage};
use rayon::prelude::*;
use regex::Regex;
use std::sync::LazyLock;

const SHARED_PATTERN: &str = r"^(?:\u{200E}|\u{200F})*\[?(\d{1,4}[-/.]\s?\d{1,4}[-/.]\s?\d{1,4})[,.]?\s\D*?(\d{1,2}[.:]\d{1,2}(?:[.:]\d{1,2})?)(?:(?:\s|\u{202F})([AaPp](?:\.\s?|\s?)[Mm]\.?))?\]?(?:\s-|:)?\s";
const USER_TAIL: &str = r"(?s)(.+?):\s(.*)";
const SYSTEM_TAIL: &str = r"(?s)(.*)";

static REGEX_USER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!("{SHARED_PATTERN}{USER_TAIL}")).unwrap()
});
static REGEX_SYSTEM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!("{SHARED_PATTERN}{SYSTEM_TAIL}")).unwrap()
});
static REGEX_ATTACHMENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:\u{200E}|\u{200F})*(?:<.+:(.+)>|([\w-]+\.\w+)\s[(<].+[)>])").unwrap()
});

/// Takes an array of lines and detects the lines that are part of a previous
/// message (multiline messages) and merges them.
///
/// It also labels messages without an author as system messages.
pub fn make_array_of_messages(lines: &[&str]) -> Vec<RawMessage> {
    make_array_of_messages_with_debug(lines, false)
}

/// Takes an array of lines and detects the lines that are part of a previous
/// message (multiline messages) and merges them with optional debug output.
///
/// It also labels messages without an author as system messages.
pub fn make_array_of_messages_with_debug(lines: &[&str], debug: bool) -> Vec<RawMessage> {
    let mut acc: Vec<RawMessage> = Vec::new();
    let regex_parser = &*REGEX_USER;
    let regex_parser_system = &*REGEX_SYSTEM;

    if debug {
        println!("🔍 DEBUG: Starting message aggregation with {} lines", lines.len());
        println!("🔍 DEBUG: User message regex: {}", regex_parser.as_str());
        println!("🔍 DEBUG: System message regex: {}", regex_parser_system.as_str());
        println!("🔍 DEBUG: =====================================");
    }

    for (line_idx, line) in lines.iter().enumerate() {
        if debug {
            println!("🔍 DEBUG: Processing line {}", line_idx + 1);
        }

        if !regex_parser.is_match(line) {
            if regex_parser_system.is_match(line) {
                if debug {
                    println!("🔍 DEBUG: ✓ Detected system message");
                }
                acc.push(RawMessage {
                    system: true,
                    msg: line.to_string(),
                });
            } else if let Some(prev_message) = acc.last_mut() {
                if debug {
                    println!("🔍 DEBUG: ↪ Appending to previous message (multiline)");
                }
                prev_message.msg.push('\n');
                prev_message.msg.push_str(line);
            } else {
                if debug {
                    println!("🔍 DEBUG: ⚠ Line doesn't match any pattern and no previous message exists");
                }
            }
        } else {
            if debug {
                println!("🔍 DEBUG: ✓ Detected user message");
            }
            acc.push(RawMessage {
                system: false,
                msg: line.to_string(),
            });
        }
    }

    if debug {
        println!("🔍 DEBUG: =====================================");
        println!("🔍 DEBUG: Message aggregation complete!");
        println!("🔍 DEBUG: Total messages found: {}", acc.len());
        let system_count = acc.iter().filter(|m| m.system).count();
        let user_count = acc.len() - system_count;
        println!("🔍 DEBUG: - User messages: {}", user_count);
        println!("🔍 DEBUG: - System messages: {}", system_count);
        println!("🔍 DEBUG: =====================================");
    }

    acc
}

fn clean_message(message: &str) -> String {
    let trimmed = message.trim_matches(|c: char| c.is_whitespace() || matches!(c, '\u{200e}' | '\u{200f}'));
    let mut result = trimmed.to_owned();
    if trimmed.as_bytes().contains(&0xe2) {
        result.retain(|c| !matches!(c, '\u{200e}' | '\u{200f}'));
    }
    result
}

// Common bracketed exports have an unambiguous header. Leave other formats
// (including AM/PM and Unicode digits) to the general regex parser.
fn bracketed(line: &str) -> Option<(&str, &str, &str)> {
    let text = line.strip_prefix('[').or_else(|| {
        line.trim_start_matches(['\u{200e}', '\u{200f}']).strip_prefix('[')
    })?;
    let b = text.as_bytes();
    if b.len() < 18 {
        return None;
    }
    let a = if b[1] == b'/' { 1 } else { 2 };
    let c = a + if b[a + 2] == b'/' { 2 } else { 3 };
    let end = c + if b[c + 3] == b',' { 3 } else { 5 };
    if b.len() < end + 12 || b[a] != b'/' || b[c] != b'/'
        || &b[end..end + 2] != b", "
        || !b[..a].iter().all(u8::is_ascii_digit)
        || !b[a + 1..c].iter().all(u8::is_ascii_digit)
        || !b[c + 1..end].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    let t = &b[end + 2..];
    if t[2] != b':' || t[5] != b':' || &t[8..10] != b"] "
        || ![t[0], t[1], t[3], t[4], t[6], t[7]].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    Some((&text[..end], &text[end + 2..end + 10], &text[end + 12..]))
}

fn split_author(body: &str) -> Option<(&str, &str)> {
    let pos = memchr::memchr(b':', body.as_bytes())?;
    if pos == 0 {
        return None;
    }
    let rest = body[pos + 1..].strip_prefix(char::is_whitespace)?;
    Some((&body[..pos], rest))
}

struct Extracted {
    first: u32,
    second: u32,
    year: i32,
    hour: u32,
    minute: u32,
    second_of_minute: u32,
    author: Option<String>,
    message: String,
    attachment: Option<Attachment>,
}

type Row<T> = Result<T, &'static str>;

pub(crate) fn parse_lines(
    input: &str,
    options: &ParseStringOptions,
) -> Result<Vec<Message>, String> {
    let mut days_first = options.days_first;
    let parse_attachments = options.parse_attachments;

    let mut starts = Vec::with_capacity(input.len() / 48 + 1);
    let mut offset = 0;
    for end in memchr::memchr_iter(b'\n', input.as_bytes()).chain([input.len()]) {
        let start = offset;
        let line = &input[start..end];
        offset = end + 1;
        let header = bracketed(line);
        // A first component above 12 takes precedence over all other evidence.
        if days_first.is_none() && let Some((date, _, _)) = header {
            let b = date.as_bytes();
            if b[1] != b'/' && &b[..2] > b"12" {
                days_first = Some(true);
            }
        }
        // The system pattern accepts any tail, including user messages.
        if header.is_some() || REGEX_SYSTEM.is_match(line) {
            starts.push(start);
        }
    }
    // Each range excludes only the newline before the next header.
    starts.push(input.len() + 1);
    let extracted = starts.par_windows(2).map(|pair| {
        extract_chunk(&input[pair[0]..pair[1] - 1], parse_attachments)
    });
    parse_parallel(extracted, days_first)
}

fn parse_parallel(
    rows: impl IndexedParallelIterator<Item = Row<Extracted>>,
    days_first: Option<bool>,
) -> Result<Vec<Message>, String> {
    if let Some(order) = days_first {
        let messages: Vec<_> = rows
            .map(|row| row.and_then(|e| finalize(e, order)))
            .collect();
        return ordered_results(messages);
    }
    finish(rows.collect(), None)
}

// Collect indexed Rayon results before propagating errors. Parallel Result
// collection can return any worker's error, not necessarily the first one.
fn ordered_results(rows: impl IntoIterator<Item = Row<Message>>) -> Result<Vec<Message>, String> {
    rows.into_iter()
        .enumerate()
        .map(|(index, row)| row.map_err(|reason| format!("message {}: {reason}", index + 1)))
        .collect()
}

fn finish(rows: Vec<Row<Extracted>>, days_first: Option<bool>) -> Result<Vec<Message>, String> {
    // Keep extraction failures in place: an earlier row can still fail calendar
    // validation once the order is known.
    let order = days_first.unwrap_or_else(|| {
        let dates = || rows.iter().flatten();
        if dates().any(|e| e.first > 12) {
            return true;
        }
        if dates().any(|e| e.second > 12) {
            return false;
        }
        let numeric_dates: Vec<Vec<i32>> = dates()
            .map(|e| vec![e.first as i32, e.second as i32, e.year])
            .collect();
        days_before_months(&numeric_dates).unwrap_or(true)
    });
    ordered_results(
        rows.into_iter()
            .map(|row| row.and_then(|e| finalize(e, order))),
    )
}

fn extract_chunk(text: &str, parse_attachments: bool) -> Row<Extracted> {
    // Classify on the first physical line, not on the continuation text.
    let first_line = memchr::memchr(b'\n', text.as_bytes()).map_or(text, |end| &text[..end]);
    if let Some((date, time, body)) = bracketed(first_line)
        // Let the regex distinguish a dash separator from a leading hyphen in the name.
        && !body.starts_with('-')
        && let Some((author, rest)) = split_author(body)
    {
        let message = &text[first_line.len() - rest.len()..];
        // The header check guarantees exactly HH:MM:SS with ASCII digits.
        let digits = time.as_bytes();
        let pair = |i: usize| u32::from(digits[i] - b'0') * 10 + u32::from(digits[i + 1] - b'0');
        return Ok(build_extracted(
            order_date_components(date),
            (pair(0), pair(3), pair(6)),
            Some(author),
            message,
            parse_attachments,
        ));
    }
    extract_regex(text, !REGEX_USER.is_match(first_line), parse_attachments)
}

fn extract_regex(text: &str, system: bool, parse_attachments: bool) -> Row<Extracted> {
    let regex = if system { &*REGEX_SYSTEM } else { &*REGEX_USER };
    let caps = regex.captures(text).ok_or("invalid message header")?;
    let date = caps.get(1).ok_or("missing date")?.as_str();
    let time = caps.get(2).ok_or("missing time")?.as_str();
    // The regex deliberately recognizes Unicode decimal digits so a bad
    // timestamp isn't silently folded into the previous message. The numeric
    // helpers require ASCII digits; date separators can include Unicode space.
    if !time.is_ascii()
        || (!date.is_ascii() && date.chars().any(|c| !c.is_ascii() && !c.is_whitespace()))
    {
        return Err("timestamp requires ASCII digits");
    }
    let (mut hour, minute, second) = parse_time_components(time);
    if let Some(ampm) = caps.get(3) {
        if !(1..=12).contains(&hour) {
            return Err("invalid 12-hour time");
        }
        hour = apply_ampm(hour, &normalize_ampm(ampm.as_str()));
    }
    let (author, message) = if system {
        (None, caps.get(4))
    } else {
        (caps.get(4).map(|m| m.as_str()), caps.get(5))
    };
    Ok(build_extracted(
        order_date_components(date),
        (hour, minute, second),
        author,
        message.ok_or("missing message")?.as_str(),
        parse_attachments,
    ))
}

fn build_extracted(
    (first, second, year): (u32, u32, i32),
    (hour, minute, second_of_minute): (u32, u32, u32),
    author_s: Option<&str>,
    message_s: &str,
    parse_attachments: bool,
) -> Extracted {
    let message = clean_message(message_s);
    let attachment = if parse_attachments {
        parse_message_attachment(&message)
    } else {
        None
    };

    Extracted {
        first,
        second,
        year,
        hour,
        minute,
        second_of_minute,
        author: author_s.map(|s| s.to_string()),
        message,
        attachment,
    }
}

fn finalize(e: Extracted, days_first: bool) -> Row<Message> {
    let (day, month) = if days_first {
        (e.first, e.second)
    } else {
        (e.second, e.first)
    };
    let date = chrono::NaiveDate::from_ymd_opt(e.year, month, day)
        .ok_or("invalid date")?
        .and_hms_opt(e.hour, e.minute, e.second_of_minute)
        .ok_or("invalid time")?
        .and_utc();
    Ok(Message {
        date,
        author: e.author,
        message: e.message,
        attachment: e.attachment,
    })
}

/// Parses a message extracting the attachment if it's present.
fn parse_message_attachment(message: &str) -> Option<Attachment> {
    // Both supported syntaxes end with a closing delimiter.
    if memchr::memchr2(b'>', b')', message.as_bytes()).is_none() {
        return None;
    }
    REGEX_ATTACHMENT.captures(message).map(|caps| Attachment {
        file_name: caps
            .get(1)
            .or_else(|| caps.get(2))
            .map_or(String::new(), |m| m.as_str().trim().to_string()),
    })
}

/// Compatibility wrapper for callers expecting a vector. On invalid input,
/// report the error to stderr and return an empty vector, never a partial chat.
/// Prefer [`try_parse_messages`] to distinguish an error from an empty chat.
pub fn parse_messages(messages: &[RawMessage], options: &ParseStringOptions) -> Vec<Message> {
    try_parse_messages(messages, options).unwrap_or_else(|error| {
        use std::io::Write;
        let _ = writeln!(std::io::stderr().lock(), "wc-parser: {error}");
        Vec::new()
    })
}

/// Parse raw messages or return the first invalid header or timestamp, numbered from one.
pub fn try_parse_messages(
    messages: &[RawMessage],
    options: &ParseStringOptions,
) -> Result<Vec<Message>, String> {
    let extract = |raw: &RawMessage| extract_regex(&raw.msg, raw.system, options.parse_attachments);
    if !options.debug {
        return parse_parallel(messages.par_iter().map(extract), options.days_first);
    }

    let rows = messages
        .iter()
        .enumerate()
        .map(|(index, raw)| {
            println!(
                "🔍 DEBUG: Processing message {} (system: {})",
                index + 1,
                raw.system
            );
            extract(raw)
        })
        .collect();
    let parsed = finish(rows, options.days_first)?;
    println!("🔍 DEBUG: Total messages processed: {}", parsed.len());
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::RawMessage;
    use chrono::{Datelike, TimeZone, Timelike, Utc};

    #[test]
    fn test_make_array_of_messages_multiline() {
        let multiline_message = vec!["23/06/2018, 01:55 p.m. - Loris: one", "two"];
        assert_eq!(
            make_array_of_messages(&multiline_message)[0].msg,
            "23/06/2018, 01:55 p.m. - Loris: one\ntwo"
        );
    }

    #[test]
    fn test_make_array_of_messages_system_flag() {
        let multiline_message = vec!["23/06/2018, 01:55 p.m. - Loris: one", "two"];
        let system_message = vec!["06/03/2017, 00:45 - You created group \"Test\""];
        let empty_message = vec!["03/02/17, 18:42 - Luke: "];
        let multiline_system_message = vec![
            "06/03/2017, 00:45 - You created group \"Test\"",
            "This is another line",
        ];

        assert!(!make_array_of_messages(&multiline_message)[0].system);
        assert!(!make_array_of_messages(&empty_message)[0].system);
        assert!(make_array_of_messages(&multiline_system_message)[0].system);
        assert!(make_array_of_messages(&system_message)[0].system);
    }

    #[test]
    fn test_make_array_of_messages_datetime_in_multiline() {
        let multiline_message = vec![
            "23/06/2018, 01:55 p.m. - Loris: one",
            "two",
            "2016-04-29 10:30:00",
        ];
        assert_eq!(
            make_array_of_messages(&multiline_message)[0].msg,
            "23/06/2018, 01:55 p.m. - Loris: one\ntwo\n2016-04-29 10:30:00"
        );
    }

    #[test]
    fn test_parse_messages_normal() {
        let messages = vec![RawMessage {
            system: false,
            msg: "23/06/2018, 01:55 a.m. - Luke: Hey!".to_string(),
        }];
        let parsed = parse_messages(&messages, &ParseStringOptions::default());

        assert_eq!(parsed[0].date.year(), 2018);
        assert_eq!(parsed[0].date.month(), 6);
        assert_eq!(parsed[0].date.day(), 23);
        assert_eq!(parsed[0].date.hour(), 1);
        assert_eq!(parsed[0].date.minute(), 55);
        assert_eq!(parsed[0].date.second(), 0);
        assert_eq!(parsed[0].author, Some("Luke".to_string()));
        assert_eq!(parsed[0].message, "Hey!".to_string());
    }

    #[test]
    fn test_parse_messages_system() {
        let messages = vec![RawMessage {
            system: true,
            msg: "06/03/2017, 00:45 - You created group \"Test\"".to_string(),
        }];
        let parsed = parse_messages(&messages, &ParseStringOptions::default());

        assert_eq!(parsed[0].date.year(), 2017);
        assert_eq!(parsed[0].date.month(), 3);
        assert_eq!(parsed[0].date.day(), 6);
        assert_eq!(parsed[0].date.hour(), 0);
        assert_eq!(parsed[0].date.minute(), 45);
        assert_eq!(parsed[0].date.second(), 0);
        assert_eq!(parsed[0].author, None);
        assert_eq!(parsed[0].message, "You created group \"Test\"".to_string());
    }

    #[test]
    fn test_parse_messages_formats() {
        let format1 = RawMessage {
            system: false,
            msg: "3/6/18, 1:55 p.m. - a: m".to_string(),
        };
        let format2 = RawMessage {
            system: false,
            msg: "03-06-2018, 01.55 PM - a: m".to_string(),
        };
        let format3 = RawMessage {
            system: false,
            msg: "13.06.18 21.25.15: a: m".to_string(),
        };
        let format4 = RawMessage {
            system: false,
            msg: "[06.13.18 21:25:15] a: m".to_string(),
        };
        let format5 = RawMessage {
            system: false,
            msg: "13.6.2018 klo 21.25.15 - a: m".to_string(),
        };
        let format6 = RawMessage {
            system: false,
            msg: "13. 6. 2018. 21:25:15 a: m".to_string(),
        };
        let format7 = RawMessage {
            system: false,
            msg: "[3/6/18 1:55:00 p. m.] a: m".to_string(),
        };
        let format8 = RawMessage {
            system: false,
            msg: "\u{200E}[3/6/18 1:55:00 p. m.] a: m".to_string(),
        };
        let format9 = RawMessage {
            system: false,
            msg: "[2018/06/13, 21:25:15] a: m".to_string(),
        };
        let format10 = RawMessage {
            system: false,
            msg: "[06/2018/13, 21:25:15] a: m".to_string(),
        };
        let format11 = RawMessage {
            system: false,
            msg: "3/6/2018 1:55 p. m. - a: m".to_string(),
        };
        let format12 = RawMessage {
            system: false,
            msg: "3/6/18, 1:55\u{202F}PM - a: m".to_string(),
        };

        let parsed1 = parse_messages(&vec![format1], &ParseStringOptions::default());
        let parsed2 = parse_messages(&vec![format2], &ParseStringOptions::default());
        let parsed3 = parse_messages(&vec![format3], &ParseStringOptions::default());
        let parsed4 = parse_messages(&vec![format4], &ParseStringOptions::default());
        let parsed5 = parse_messages(&vec![format5], &ParseStringOptions::default());
        let parsed6 = parse_messages(&vec![format6], &ParseStringOptions::default());
        let parsed7 = parse_messages(&vec![format7], &ParseStringOptions::default());
        let parsed8 = parse_messages(&vec![format8], &ParseStringOptions::default());
        let parsed9 = parse_messages(&vec![format9], &ParseStringOptions::default());
        let parsed10 = parse_messages(&vec![format10], &ParseStringOptions::default());
        let parsed11 = parse_messages(&vec![format11], &ParseStringOptions::default());
        let parsed12 = parse_messages(&vec![format12], &ParseStringOptions::default());

        let expected1 = Utc.with_ymd_and_hms(2018, 6, 3, 13, 55, 0).unwrap();
        let expected2 = Utc.with_ymd_and_hms(2018, 6, 13, 21, 25, 15).unwrap();

        assert_eq!(parsed1[0].date, expected1);
        assert_eq!(parsed2[0].date, expected1);
        assert_eq!(parsed3[0].date, expected2);
        assert_eq!(parsed4[0].date, expected2);
        assert_eq!(parsed5[0].date, expected2);
        assert_eq!(parsed6[0].date, expected2);
        assert_eq!(parsed7[0].date, expected1);
        assert_eq!(parsed8[0].date, expected1);
        assert_eq!(parsed9[0].date, expected2);
        assert_eq!(parsed10[0].date, expected2);
        assert_eq!(parsed11[0].date, expected1);
        assert_eq!(parsed12[0].date, expected1);
    }

    #[test]
    fn test_parse_messages_days_first_option() {
        let messages = vec![RawMessage {
            system: false,
            msg: "3/6/18, 1:55 p.m. - a: m".to_string(),
        }];
        let parsed_day_first = parse_messages(
            &messages,
            &ParseStringOptions {
                days_first: Some(true),
                ..Default::default()
            },
        );
        let parsed_month_first = parse_messages(
            &messages,
            &ParseStringOptions {
                days_first: Some(false),
                ..Default::default()
            },
        );

        assert_eq!(parsed_day_first[0].date.day(), 3);
        assert_eq!(parsed_day_first[0].date.month(), 6);
        assert_eq!(parsed_month_first[0].date.day(), 6);
        assert_eq!(parsed_month_first[0].date.month(), 3);
    }

    #[test]
    fn test_parse_messages_attachments() {
        let format1 = "3/6/18, 1:55 p.m. - a: < attached: 00000042-PHOTO-2020-06-07-15-13-20.jpg >";
        let format2 = "3/6/18, 1:55 p.m. - a: IMG-20210428-WA0001.jpg (file attached)";
        let format3 = "3/6/18, 1:55 p.m. - a: 2015-08-04-PHOTO-00004762.jpg <\u{200E}attached>";
        let format4 = "3/6/18, 1:55 p.m. - a: \u{200E}4f2680f1db95a8454775cc2eefc95bfc.jpg (Datei angehängt)\nDir auch frohe Ostern.";
        let messages = vec![
            RawMessage {
                system: false,
                msg: format1.to_string(),
            },
            RawMessage {
                system: false,
                msg: "3/6/18, 1:55 p.m. - a: m".to_string(),
            },
            RawMessage {
                system: false,
                msg: format2.to_string(),
            },
            RawMessage {
                system: false,
                msg: format3.to_string(),
            },
            RawMessage {
                system: false,
                msg: format4.to_string(),
            },
        ];

        let parsed_without_attachments = parse_messages(
            &messages,
            &ParseStringOptions {
                parse_attachments: false,
                ..Default::default()
            },
        );
        let parsed_with_attachments = parse_messages(
            &messages,
            &ParseStringOptions {
                parse_attachments: true,
                ..Default::default()
            },
        );

        assert_eq!(
            parsed_with_attachments[0]
                .attachment
                .as_ref()
                .unwrap()
                .file_name,
            "00000042-PHOTO-2020-06-07-15-13-20.jpg"
        );
        assert!(parsed_without_attachments[0].attachment.is_none());
        assert!(parsed_with_attachments[1].attachment.is_none());
        assert_eq!(
            parsed_with_attachments[2]
                .attachment
                .as_ref()
                .unwrap()
                .file_name,
            "IMG-20210428-WA0001.jpg"
        );
        assert_eq!(
            parsed_with_attachments[3]
                .attachment
                .as_ref()
                .unwrap()
                .file_name,
            "2015-08-04-PHOTO-00004762.jpg"
        );
        assert_eq!(
            parsed_with_attachments[4]
                .attachment
                .as_ref()
                .unwrap()
                .file_name,
            "4f2680f1db95a8454775cc2eefc95bfc.jpg"
        );
    }

    #[test]
    fn test_parse_messages_sticker_with_u200e() {
        // This simulates a sticker message with U+200E both at the beginning and before "sticker omitted"
        let sticker_message = "\u{200E}[23/10/21, 18:44:02] Iago: \u{200E}sticker omitted".to_string();
        let messages = vec![RawMessage {
            system: false,
            msg: sticker_message,
        }];
        let parsed = parse_messages(&messages, &ParseStringOptions::default());

        assert_eq!(parsed[0].date.year(), 2021);
        assert_eq!(parsed[0].date.month(), 10);
        assert_eq!(parsed[0].date.day(), 23);
        assert_eq!(parsed[0].date.hour(), 18);
        assert_eq!(parsed[0].date.minute(), 44);
        assert_eq!(parsed[0].date.second(), 2);
        assert_eq!(parsed[0].author, Some("Iago".to_string()));
        // The message should NOT contain the U+200E character
        assert_eq!(parsed[0].message, "sticker omitted");
    }
}
