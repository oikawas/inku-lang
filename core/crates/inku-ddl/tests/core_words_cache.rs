//! A process-wide cache must not keep what the retired Saijiki v4 reader saw (D-1, D-9).
//!
//! This binary holds one test on purpose: the caches (`plugin_name_is_core_word`,
//! `work_plan_vocabulary`) are built once per process, so what they hold depends on which
//! reader asked first. Here the v4 migration asks first, on the same thread that then reads
//! the current edition. `core_words_cache_across_threads.rs` does the same on another thread.

#[path = "core_words_cache/support.rs"]
mod common;

#[test]
fn the_current_edition_keeps_its_own_words_after_the_v4_reader_filled_the_caches() {
    common::fill_caches_from_the_v4_reader();
    common::assert_current_edition_words();
}
