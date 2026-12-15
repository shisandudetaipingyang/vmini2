use std::fs::OpenOptions;
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use vmini_cache::{
    load_snapshot, save_snapshot_atomic, BookMeta, LocalStore, MutationOp, PageKey,
    PageRingCache,
};
use vmini_core::PANEL_PIXELS;

fn temp_root(name: &str) -> std::path::PathBuf {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    std::env::temp_dir().join(format!("vmini-cache-{name}-{stamp}"))
}

#[test]
fn stress_1000_page_turns_zero_alias_eviction() {
    let mut cache = PageRingCache::with_page_size(4096);
    let buf = vec![0x5a; 4096];
    for cur in 0..1000_u32 {
        let key = PageKey { book_hash: 1, chapter_idx: 0, page_no: cur };
        cache.set_active(key);
        cache.put(key, &buf);
        let alias = PageKey { book_hash: 1, chapter_idx: 0, page_no: cur + 16 };
        assert!(!cache.put(alias, &buf));
        assert!(cache.get(key).is_some());
    }
    assert!(cache.stats().0 >= 1000);
}

#[test]
fn snapshot_atomic_roundtrip_and_bitflip_rejection() {
    let root = temp_root("snapshot");
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("panel.snapshot");
    let pixels = vec![0x37_u8; PANEL_PIXELS];
    save_snapshot_atomic(&path, &pixels).unwrap();
    assert_eq!(load_snapshot(&path).unwrap(), pixels);
    let mut bytes = std::fs::read(&path).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    std::fs::write(&path, bytes).unwrap();
    assert!(load_snapshot(&path).is_err());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn crash_truncated_mutations_log_recovery() {
    let root = temp_root("mutations");
    std::fs::create_dir_all(&root).unwrap();
    let book_id = "book-1".to_owned();
    {
        let mut store = LocalStore::open(&root).unwrap();
        store.upsert_book(BookMeta {
            book_id: book_id.clone(),
            title: "Stress Book".into(),
            author: "Author".into(),
            chapter_count: 1,
            cur_chapter: 0,
            cur_page: 0,
            updated_at: 0,
        });
        store.record_mutation_fast(MutationOp::UpdateProgress {
            book_id: book_id.clone(),
            chapter_idx: 0,
            page_no: 42,
            ts: 1,
        });
        store.flush_idle().unwrap();
        let mut log = OpenOptions::new().append(true).open(root.join("mutations.log")).unwrap();
        writeln!(log, "deadbeef U\ttruncated").unwrap();
    }
    let store = LocalStore::open(&root).unwrap();
    assert_eq!(store.books().iter().find(|b| b.book_id == book_id).unwrap().cur_page, 42);
    let _ = std::fs::remove_dir_all(root);
}
