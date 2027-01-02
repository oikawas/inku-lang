//! T-ALLOC-1: `render` and `seek` allocate nothing (a real-time audio thread
//! must not wait on the allocator). This test binary counts the allocations of the
//! thread that renders.

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use common::{SEAMS, WORST, render, synth};

struct Counting;

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static COUNT: Cell<u64> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNTING.with(Cell::get) {
            COUNT.with(|count| count.set(count.get() + 1));
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if COUNTING.with(Cell::get) {
            COUNT.with(|count| count.set(count.get() + 1));
        }
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[test]
fn t_alloc_1_render_allocates_nothing() {
    for name in SEAMS.iter().copied().chain(["layers_w03", WORST]) {
        let mut synth = synth(name);
        let mut out = vec![0.0_f32; 2 * 333];
        // Over a seam, with notes starting, tied, stolen and released.
        let frames = synth.cycle_length().min(40 * 48_000) as usize + 48_000;
        let _ = render(&mut synth, 4800, 4800);
        COUNT.with(|count| count.set(0));
        COUNTING.with(|counting| counting.set(true));
        for _ in 0..frames / 333 {
            synth.render(&mut out);
        }
        synth.seek(synth.cycle_length() / 2);
        COUNTING.with(|counting| counting.set(false));
        assert_eq!(COUNT.with(Cell::get), 0, "{name}");
    }
}
