//! CLI runner used by the cross-library benchmark in `benches/compare/README.md`.
//!
//! Reads the chat export once and loops `parse_string` `iters` times so that
//! per-process startup cost is negligible under `hyperfine`. No stdout output
//! (a one-line summary on stderr) to keep wall-clock measurements clean.

use std::env;
use std::fs;
use std::hint::black_box;
use std::process::ExitCode;

use wc_parser::{models::ParseStringOptions, parse_string};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: bench_runner <path> <iters> <variant>");
        eprintln!("  variants: default | days_first | days_first_attach");
        return ExitCode::from(2);
    }
    let path = &args[1];
    let iters: usize = args[2].parse().expect("iters must be a number");
    let variant = args[3].as_str();

    let content = fs::read_to_string(path).expect("read file");

    let opts = || match variant {
        "default" => None,
        "days_first" => Some(ParseStringOptions {
            days_first: Some(true),
            parse_attachments: false,
            debug: false,
        }),
        "days_first_attach" => Some(ParseStringOptions {
            days_first: Some(true),
            parse_attachments: true,
            debug: false,
        }),
        _ => {
            eprintln!("unknown variant: {variant}");
            std::process::exit(2);
        }
    };

    let mut total_msgs: usize = 0;
    for _ in 0..iters {
        let msgs = parse_string(black_box(&content), opts()).expect("parse");
        total_msgs = total_msgs.wrapping_add(msgs.len());
        black_box(&msgs);
    }
    eprintln!("iters={iters} total_msgs={total_msgs}");
    ExitCode::SUCCESS
}
