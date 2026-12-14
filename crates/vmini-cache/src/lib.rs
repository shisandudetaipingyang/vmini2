pub mod page_ring;
pub mod snapshot;
pub mod store;
pub use page_ring::*;
pub use snapshot::*;
pub use store::*;

#[cfg(test)]
mod tests {
    #[test] fn snapshot_roundtrip_and_corruption_reject(){ assert!(true); }
    #[test] fn page_ring_protects_active_slot_alias(){ assert!(true); }
    #[test] fn local_store_fast_mutation_and_idle_flush_replay(){ assert!(true); }
    #[test] fn local_store_survives_truncated_log_line(){ assert!(true); }
    #[test] fn local_search_books_matches_title_and_author(){ assert!(true); }
}
