use std::hint::black_box;
use std::thread;

use super::{CountingAllocator, Usage, count, measure};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn nothing_allocated_counts_zero() {
    let buffer: Vec<u8> = Vec::with_capacity(8);
    assert_eq!(count(|| black_box(buffer.capacity())), 0);
    assert_eq!(measure(|| black_box(buffer.capacity())), Usage::default());
}

#[test]
fn each_allocation_counts_once() {
    assert_eq!(count(|| black_box(Vec::<u8>::with_capacity(8))), 1);
    assert_eq!(count(|| black_box(vec![0_u8; 8])), 1);
    assert_eq!(
        count(|| {
            let mut buffer: Vec<u8> = Vec::with_capacity(1);
            buffer.reserve(64);
            black_box(buffer)
        }),
        2
    );
}

#[test]
fn bytes_count_each_request_and_reallocations_at_their_new_size() {
    let usage = measure(|| {
        let mut buffer: Vec<u8> = Vec::with_capacity(16);
        buffer.reserve_exact(64);
        black_box(buffer)
    });
    assert_eq!(usage.allocations, 2);
    assert_eq!(usage.bytes, 16 + 64);
    assert_eq!(usage.peak, 64);
}

#[test]
fn the_peak_is_the_most_held_at_once() {
    let usage = measure(|| {
        drop(black_box(vec![0_u8; 100]));
        black_box(vec![0_u8; 40])
    });
    assert_eq!(usage.bytes, 140);
    assert_eq!(usage.peak, 100);
}

#[test]
fn the_peak_ignores_what_was_held_before() {
    let held = black_box(vec![0_u8; 1_000]);
    let usage = measure(|| black_box(vec![0_u8; 10]));
    assert_eq!(usage.peak, 10);
    drop(held);
}

#[test]
fn an_inner_measure_leaves_the_outer_peak_alone() {
    let outer = measure(|| {
        drop(black_box(vec![0_u8; 200]));
        let inner = measure(|| black_box(vec![0_u8; 50]));
        assert_eq!(inner.peak, 50);
    });
    assert_eq!(outer.peak, 200);
    assert_eq!(outer.bytes, 250);
}

#[test]
fn a_thread_counts_its_own_allocations() {
    let usage = thread::spawn(|| measure(|| black_box(vec![1_u8; 4])))
        .join()
        .unwrap();
    assert_eq!(usage.allocations, 1);
    assert_eq!(usage.bytes, 4);
}
