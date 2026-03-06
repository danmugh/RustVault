use auth::keys;
use criterion::{black_box, criterion_group, criterion_main, Criterion};

fn bench_hash_key(c: &mut Criterion) {
    let raw = "rv_deadbeef1234567890abcdef1234567890abcdef1234567890abcdef12345678";

    c.bench_function("hash_key_sha256", |b| {
        b.iter(|| keys::hash_key(black_box(raw)))
    });
}

fn bench_generate_key(c: &mut Criterion) {
    c.bench_function("generate_api_key", |b| b.iter(keys::generate));
}

criterion_group!(benches, bench_hash_key, bench_generate_key);
criterion_main!(benches);
