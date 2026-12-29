use chrono::offset::TimeZone;
use chrono::{Datelike, Timelike, Utc};
use std::fs;
use std::path::PathBuf;
use wc_parser::models::ParseStringOptions;
use wc_parser::{parse_file, parse_string};

const CHAT_EXAMPLE: &str = r#"06/03/2017, 00:45 - Messages to this group are now secured with end-to-end encryption. Tap for more info.
06/03/2017, 00:45 - You created group "ShortChat"
06/03/2017, 00:45 - Sample User: This is a test message
08/05/2017, 01:48 - TestBot: Hey I'm a test too!
09/04/2017, 01:50 - +410123456789: How are you?
Is everything alright?"#;

#[test]
fn bracketed_and_mixed_exports_match_regex_parser() {
    use wc_parser::parser::{make_array_of_messages, parse_messages};
    let input = concat!(
        "ignored preamble\n",
        "[2/1/24, 01:02:03] Alice: hello\r\n",
        "second line\n\n",
        "\u{200e}[13/10/24, 23:59:59] Bob:\u{202f}<attached: file.jpg>\n",
        "[14/10/24, 00:00:00] system event\n",
        "continuation: still system\n",
        "[15/10/24, 10:11:12] A:B: file.png (attached)\n",
        "[15/10/2024, 10:11:13] A: \u{200e}one\u{200f} two\u{200e}\n",
        "16/10/2024, 12:30 - Carol: end\n",
    );
    let raw = make_array_of_messages(&input.split('\n').collect::<Vec<_>>());
    for days_first in [None, Some(true)] {
        let opts = ParseStringOptions { days_first, parse_attachments: true, debug: false };
        let expected = parse_messages(&raw, &opts);
        assert_eq!(parse_string(input, Some(opts)).unwrap(), expected);
    }
}

#[test]
fn test_parse_string_empty() {
    assert_eq!(parse_string("", None).unwrap().len(), 0);
}

#[test]
fn test_parse_string_count() {
    let messages = parse_string(CHAT_EXAMPLE, None).unwrap();
    assert_eq!(messages.len(), 5);
}

#[test]
fn test_parse_string_multiline() {
    let messages = parse_string(CHAT_EXAMPLE, None).unwrap();
    assert_eq!(messages[4].message, "How are you?\nIs everything alright?");
}

#[test]
fn test_issue_237() {
    let messages = parse_string("30/12/2020 13:00 - a: m\n13/1/2021 13:00 - a: m", None).unwrap();
    assert_eq!(
        messages[0].date,
        Utc.with_ymd_and_hms(2020, 12, 30, 13, 0, 0).unwrap()
    );
    assert_eq!(
        messages[1].date,
        Utc.with_ymd_and_hms(2021, 1, 13, 13, 0, 0).unwrap()
    );
}

#[test]
fn test_parse_string_normal_user_message() {
    let parsed = parse_string("23/06/2018, 01:55 a.m. - Luke: Hey!", None).unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].date.year(), 2018);
    assert_eq!(parsed[0].date.month(), 6);
    assert_eq!(parsed[0].date.day(), 23);
    assert_eq!(parsed[0].date.hour(), 1);
    assert_eq!(parsed[0].date.minute(), 55);
    assert_eq!(parsed[0].date.second(), 0);
    assert_eq!(parsed[0].author, Some("Luke".to_string()));
    assert_eq!(parsed[0].message, "Hey!");
}

#[test]
fn test_parse_string_system_message() {
    let parsed = parse_string("06/03/2017, 00:45 - You created group \"Test\"", None).unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].date.year(), 2017);
    assert_eq!(parsed[0].date.month(), 3);
    assert_eq!(parsed[0].date.day(), 6);
    assert_eq!(parsed[0].date.hour(), 0);
    assert_eq!(parsed[0].date.minute(), 45);
    assert_eq!(parsed[0].author, None);
    assert_eq!(parsed[0].message, "You created group \"Test\"");
}

#[test]
fn test_parse_string_all_formats() {
    let expected_13_55 = Utc.with_ymd_and_hms(2018, 6, 3, 13, 55, 0).unwrap();
    let expected_21_25 = Utc.with_ymd_and_hms(2018, 6, 13, 21, 25, 15).unwrap();

    let cases: &[(&str, chrono::DateTime<Utc>)] = &[
        ("3/6/18, 1:55 p.m. - a: m", expected_13_55),
        ("03-06-2018, 01.55 PM - a: m", expected_13_55),
        ("13.06.18 21.25.15: a: m", expected_21_25),
        ("[06.13.18 21:25:15] a: m", expected_21_25),
        ("13.6.2018 klo 21.25.15 - a: m", expected_21_25),
        ("13. 6. 2018. 21:25:15 a: m", expected_21_25),
        ("[3/6/18 1:55:00 p. m.] a: m", expected_13_55),
        ("\u{200E}[3/6/18 1:55:00 p. m.] a: m", expected_13_55),
        ("[2018/06/13, 21:25:15] a: m", expected_21_25),
        ("[06/2018/13, 21:25:15] a: m", expected_21_25),
        ("3/6/2018 1:55 p. m. - a: m", expected_13_55),
        ("3/6/18, 1:55\u{202F}PM - a: m", expected_13_55),
    ];

    for (input, expected) in cases {
        let parsed = parse_string(input, None).unwrap();
        assert_eq!(parsed.len(), 1, "failed to parse one message from: {input}");
        assert_eq!(parsed[0].date, *expected, "wrong date for: {input}");
        assert_eq!(parsed[0].author.as_deref(), Some("a"));
        assert_eq!(parsed[0].message, "m");
    }
}

fn parse_both_modes(
    input: &str,
    days_first: Option<bool>,
) -> Result<Vec<wc_parser::models::Message>, String> {
    let opts = |debug| {
        Some(ParseStringOptions {
            days_first,
            debug,
            ..Default::default()
        })
    };
    let result = parse_string(input, opts(false));
    assert_eq!(parse_string(input, opts(true)), result);
    result
}

#[test]
fn bracketed_separator_matches_both_modes() {
    let input = concat!(
        "[15/11/26, 12:34:56] - Unit: x\n",
        "[15/11/26, 12:35:00] -Unit: y\n",
        "[15/11/26, 12:36:00] - - Unit: z",
    );
    let rows = parse_both_modes(input, None).unwrap();
    assert_eq!(rows[0].author.as_deref(), Some("Unit"));
    assert_eq!(rows[1].author.as_deref(), Some("-Unit"));
    assert_eq!(rows[2].author.as_deref(), Some("- Unit"));
}

#[test]
fn invalid_timestamps_are_errors_in_both_modes() {
    for (header, days_first, reason) in [
        ("[31/02/2024, 12:00:00]", None, "invalid date"),
        ("[00/03/24, 12:00:00]", None, "invalid date"),
        ("[02/29/24, 12:00:00]", Some(true), "invalid date"),
        ("[13/03/24, 24:00:00]", None, "invalid time"),
        ("13.03.24 22.60 -", None, "invalid time"),
        ("[13/03/24, 23:59:60]", None, "invalid time"),
        ("13/03/24, 00:25 PM -", None, "invalid 12-hour time"),
        ("13/03/24, 13:25 a.m. -", None, "invalid 12-hour time"),
        (
            "[١٣/٠٣/٢٠٢٤, ١٤:٢٥:٣٦]",
            None,
            "timestamp requires ASCII digits",
        ),
        (
            "[1٣/03/24, 12:00:00]",
            None,
            "timestamp requires ASCII digits",
        ),
        (
            "[13/03/24, 12:00:０1]",
            None,
            "timestamp requires ASCII digits",
        ),
    ] {
        let input = format!("{header} Sentinel: never quote this");
        assert_eq!(
            parse_both_modes(&input, days_first).unwrap_err(),
            format!("message 1: {reason}"),
            "{header}"
        );
    }
}

#[test]
fn first_invalid_message_wins_even_before_order_is_known() {
    let input = concat!(
        "preamble\n[03/04/24, 00:00:00] A: ok\ncontinuation\n",
        "29.02.2023 12:00 - system event\n",
        "[03/04/24, ١٢:00:00] B: later extraction error\n",
        "[03/04/24, 25:00:00] C: later time error",
    );
    for days_first in [None, Some(true)] {
        assert_eq!(
            parse_both_modes(input, days_first).unwrap_err(),
            "message 2: invalid date"
        );
    }
}

#[test]
fn valid_timestamp_boundaries_and_date_order_are_preserved() {
    for (header, days_first, month, day, hour) in [
        ("29.\u{202f}02. 24 12:00 a.m. -", None, 2, 29, 0),
        ("[2024/02/29, 12:00 PM]", None, 2, 29, 12),
        ("[2024/03/04, 01:00:00]", None, 4, 3, 1),
        ("[03/2024/04, 01:00:00]", Some(false), 3, 4, 1),
    ] {
        let input = format!("{header} A: ١٢٣");
        let rows = parse_both_modes(&input, days_first).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0].date,
            Utc.with_ymd_and_hms(2024, month, day, hour, 0, 0).unwrap()
        );
        assert_eq!(rows[0].message, "١٢٣");
    }
}

#[test]
fn malformed_raw_records_reject_the_whole_batch() {
    use wc_parser::models::RawMessage;
    use wc_parser::parser::{parse_messages, try_parse_messages};

    let rows = [
        RawMessage {
            system: true,
            msg: "13/03/24, 00:00 - event".into(),
        },
        RawMessage {
            system: false,
            msg: "13/03/24, 00:00 - missing author".into(),
        },
    ];
    let opts = ParseStringOptions::default();
    assert_eq!(
        try_parse_messages(&rows, &opts).unwrap_err(),
        "message 2: invalid message header"
    );
    assert!(parse_messages(&rows, &opts).is_empty());
}

#[test]
fn test_parse_string_days_first_option() {
    let input = "3/6/18, 1:55 p.m. - a: m";

    let day_first = parse_string(
        input,
        Some(ParseStringOptions {
            days_first: Some(true),
            ..Default::default()
        }),
    )
    .unwrap();
    let month_first = parse_string(
        input,
        Some(ParseStringOptions {
            days_first: Some(false),
            ..Default::default()
        }),
    )
    .unwrap();

    assert_eq!(day_first[0].date.day(), 3);
    assert_eq!(day_first[0].date.month(), 6);
    assert_eq!(month_first[0].date.day(), 6);
    assert_eq!(month_first[0].date.month(), 3);
}

#[test]
fn test_parse_string_attachments() {
    let input = "\
3/6/18, 1:55 p.m. - a: < attached: 00000042-PHOTO-2020-06-07-15-13-20.jpg >
3/6/18, 1:55 p.m. - a: m
3/6/18, 1:55 p.m. - a: IMG-20210428-WA0001.jpg (file attached)
3/6/18, 1:55 p.m. - a: 2015-08-04-PHOTO-00004762.jpg <\u{200E}attached>
3/6/18, 1:55 p.m. - a: \u{200E}4f2680f1db95a8454775cc2eefc95bfc.jpg (Datei angehängt)
Dir auch frohe Ostern.";

    let without = parse_string(
        input,
        Some(ParseStringOptions {
            parse_attachments: false,
            ..Default::default()
        }),
    )
    .unwrap();
    let with = parse_string(
        input,
        Some(ParseStringOptions {
            parse_attachments: true,
            ..Default::default()
        }),
    )
    .unwrap();

    assert_eq!(with.len(), 5);
    assert!(without.iter().all(|m| m.attachment.is_none()));

    assert_eq!(
        with[0].attachment.as_ref().unwrap().file_name,
        "00000042-PHOTO-2020-06-07-15-13-20.jpg"
    );
    assert!(with[1].attachment.is_none());
    assert_eq!(
        with[2].attachment.as_ref().unwrap().file_name,
        "IMG-20210428-WA0001.jpg"
    );
    assert_eq!(
        with[3].attachment.as_ref().unwrap().file_name,
        "2015-08-04-PHOTO-00004762.jpg"
    );
    assert_eq!(
        with[4].attachment.as_ref().unwrap().file_name,
        "4f2680f1db95a8454775cc2eefc95bfc.jpg"
    );
}

#[test]
fn test_parse_string_sticker_with_u200e() {
    let parsed = parse_string(
        "\u{200E}[23/10/21, 18:44:02] Iago: \u{200E}sticker omitted",
        None,
    )
    .unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].date.year(), 2021);
    assert_eq!(parsed[0].date.month(), 10);
    assert_eq!(parsed[0].date.day(), 23);
    assert_eq!(parsed[0].date.hour(), 18);
    assert_eq!(parsed[0].date.minute(), 44);
    assert_eq!(parsed[0].date.second(), 2);
    assert_eq!(parsed[0].author.as_deref(), Some("Iago"));
    assert_eq!(parsed[0].message, "sticker omitted");
    assert!(!parsed[0].message.contains('\u{200E}'));
    assert!(!parsed[0].message.contains('\u{200F}'));
}

#[test]
fn test_parse_string_orphan_continuation_before_first_message() {
    let parsed = parse_string(
        "some bare continuation line\nanother orphan line\n06/03/2017, 00:45 - Alice: hello",
        None,
    )
    .unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].author.as_deref(), Some("Alice"));
    assert_eq!(parsed[0].message, "hello");
}

#[test]
fn test_parse_string_system_message_multiline() {
    let parsed = parse_string(
        "06/03/2017, 00:45 - You created group \"Test\"\nSecond system line",
        None,
    )
    .unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].author, None);
    assert_eq!(
        parsed[0].message,
        "You created group \"Test\"\nSecond system line"
    );
}

#[test]
fn test_parse_string_trailing_whitespace_lines_are_skipped() {
    let parsed = parse_string(
        "06/03/2017, 00:45 - Alice: hi\n\n\n",
        None,
    )
    .unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].message, "hi");
}

#[test]
fn test_parse_file_roundtrip() {
    let dir: PathBuf = std::env::var_os("CARGO_TARGET_TMPDIR")
        .map(Into::into)
        .unwrap_or_else(std::env::temp_dir);
    let path = dir.join("wc_parser_test_parse_file.txt");
    fs::write(&path, CHAT_EXAMPLE).unwrap();

    let messages = parse_file(&path, None).unwrap();
    assert_eq!(messages.len(), 5);
    assert_eq!(
        messages[4].message,
        "How are you?\nIs everything alright?"
    );

    fs::remove_file(&path).ok();
}

#[test]
fn test_parse_string_trims_trailing_whitespace_inside_message() {
    let parsed = parse_string("06/03/2017, 00:45 - Alice: hi   \t  ", None).unwrap();
    assert_eq!(parsed[0].message, "hi");
}

#[test]
fn test_parse_string_debug_mode_runs_without_panic() {
    let parsed = parse_string(
        CHAT_EXAMPLE,
        Some(ParseStringOptions {
            debug: true,
            ..Default::default()
        }),
    )
    .unwrap();
    assert_eq!(parsed.len(), 5);
    assert_eq!(parsed[4].message, "How are you?\nIs everything alright?");
}

fn invalid_file_error(label: &str, data: &[u8]) -> std::io::Error {
    use std::io::Write;

    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("invalid-{label}-{}.txt", std::process::id()));
    fs::File::create_new(&path)
        .unwrap()
        .write_all(data)
        .unwrap();
    let result = parse_file(&path, None);
    fs::remove_file(path).unwrap();
    result.unwrap_err()
}

#[test]
fn test_parse_file_invalid_utf8_returns_invalid_data() {
    let error = invalid_file_error("utf8", &[0xff]);
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
}

#[test]
fn invalid_file_timestamp_returns_invalid_data() {
    let error = invalid_file_error("timestamp", b"[13/03/24, 25:00:00] A: invalid");
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    assert_eq!(error.to_string(), "message 1: invalid time");
}

#[test]
fn test_parse_file_missing_file_returns_error() {
    let result = parse_file("/nonexistent/path/that/should/not/exist.txt", None);
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err().kind(),
        std::io::ErrorKind::NotFound
    );
}

#[test]
fn test_parse_file_with_days_first_option() {
    let dir: PathBuf = std::env::var_os("CARGO_TARGET_TMPDIR")
        .map(Into::into)
        .unwrap_or_else(std::env::temp_dir);
    let path = dir.join("wc_parser_test_parse_file_opts.txt");
    fs::write(&path, "3/6/18, 1:55 p.m. - a: m").unwrap();

    let parsed = parse_file(
        &path,
        Some(ParseStringOptions {
            days_first: Some(false),
            ..Default::default()
        }),
    )
    .unwrap();
    assert_eq!(parsed[0].date.day(), 6);
    assert_eq!(parsed[0].date.month(), 3);

    fs::remove_file(&path).ok();
}
