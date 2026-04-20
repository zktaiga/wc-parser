use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use std::fs;
use std::path::PathBuf;
use wc_parser::{parse_file, parse_string};
use wc_parser::models::ParseStringOptions;

fn sample_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("_chat.txt")
}

fn bench_parse(c: &mut Criterion) {
    let path = sample_path();
    let content = fs::read_to_string(&path).expect("read _chat.txt");
    let bytes = content.len() as u64;

    let mut group = c.benchmark_group("parse");
    group.throughput(Throughput::Bytes(bytes));
    group.sample_size(20);

    group.bench_function(BenchmarkId::new("parse_string", "default"), |b| {
        b.iter(|| parse_string(&content, None).unwrap())
    });

    group.bench_function(BenchmarkId::new("parse_string", "days_first_known"), |b| {
        b.iter(|| {
            parse_string(
                &content,
                Some(ParseStringOptions {
                    days_first: Some(true),
                    parse_attachments: false,
                    debug: false,
                }),
            )
            .unwrap()
        })
    });

    group.bench_function(BenchmarkId::new("parse_string", "with_attachments"), |b| {
        b.iter(|| {
            parse_string(
                &content,
                Some(ParseStringOptions {
                    days_first: Some(true),
                    parse_attachments: true,
                    debug: false,
                }),
            )
            .unwrap()
        })
    });

    group.bench_function(BenchmarkId::new("parse_file", "default"), |b| {
        b.iter(|| parse_file(&path, None).unwrap())
    });

    group.finish();
}

criterion_group!(benches, bench_parse);
criterion_main!(benches);
