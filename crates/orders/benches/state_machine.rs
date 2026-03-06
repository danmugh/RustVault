use criterion::{black_box, criterion_group, criterion_main, Criterion};
use orders::state::OrderStatus;
use std::str::FromStr;

fn bench_status_parse(c: &mut Criterion) {
    c.bench_function("parse_pending", |b| {
        b.iter(|| OrderStatus::from_str(black_box("pending")).unwrap())
    });
    c.bench_function("parse_cancelled", |b| {
        b.iter(|| OrderStatus::from_str(black_box("cancelled")).unwrap())
    });
}

fn bench_can_transition(c: &mut Criterion) {
    c.bench_function("pending_can_transition_to_filled", |b| {
        b.iter(|| {
            black_box(OrderStatus::Pending).can_transition_to(black_box(&OrderStatus::Filled))
        })
    });
    c.bench_function("filled_cannot_transition_to_cancelled", |b| {
        b.iter(|| {
            black_box(OrderStatus::Filled).can_transition_to(black_box(&OrderStatus::Cancelled))
        })
    });
}

fn bench_transition_to(c: &mut Criterion) {
    c.bench_function("transition_pending_to_cancelled_ok", |b| {
        b.iter(|| {
            black_box(OrderStatus::Pending)
                .transition_to(black_box(OrderStatus::Cancelled))
                .is_ok()
        })
    });
    c.bench_function("transition_filled_to_cancelled_err", |b| {
        b.iter(|| {
            black_box(OrderStatus::Filled)
                .transition_to(black_box(OrderStatus::Cancelled))
                .is_err()
        })
    });
}

criterion_group!(
    benches,
    bench_status_parse,
    bench_can_transition,
    bench_transition_to
);
criterion_main!(benches);
