//! The same check as `core_words_cache.rs`, with the v4 reader on another thread than the
//! one that reads the current edition afterwards: the reader is thread-local but the
//! caches are not (D-9). One test per binary, for the reason given there.

#[path = "core_words_cache/support.rs"]
mod common;

#[test]
fn the_caches_a_migration_thread_filled_do_not_reach_the_current_edition_on_this_thread() {
    std::thread::spawn(common::fill_caches_from_the_v4_reader)
        .join()
        .unwrap();
    common::assert_current_edition_words();
}
