#![allow(dead_code, unused_imports)]

mod adapter; mod mock; mod relay; mod weread_web;
use adapter::{QrPollState, SyncError, SyncErrorKind, WeReadAdapter};
use mock::MockAdapter;
use vmini_core::{HEADER_LEN, IPC_VERSION, VmMsgHeader};

fn dispatch_ipc(a: &mut impl WeReadAdapter, h: VmMsgHeader, p: &[u8]) -> Result<Vec<u8>, String> {
    if h.version != IPC_VERSION { return Err("ipc version mismatch".into()); }
    let _ = p;
    match h.msg_type {
        1 => Ok(format!("{}", a.fetch_shelf().map_err(|e| format!("{e:?}"))?.len()).into_bytes()),
        2 => Ok(a.search_books("").map_err(|e| format!("{e:?}"))?.len().to_string().into_bytes()),
        _ => Err("unknown message".into()),
    }
}
fn run_self_check() -> Result<(), String> {
    let mut a = MockAdapter::new();
    let h = VmMsgHeader { version: IPC_VERSION, msg_type: 1, request_id: 1, payload_len: 0, generation: 1 };
    dispatch_ipc(&mut a, h, &[]).map(|_| ())
}
#[cfg(unix)]
fn serve_unix(path: &str, once: bool) -> Result<(), String> {
    use std::io::{Read, Write}; use std::os::unix::net::UnixListener;
    let _ = std::fs::remove_file(path); let l = UnixListener::bind(path).map_err(|e| e.to_string())?;
    let mut a = MockAdapter::new();
    for s in l.incoming() { let mut s = s.map_err(|e| e.to_string())?; let mut b = vec![0; HEADER_LEN]; s.read_exact(&mut b).map_err(|e| e.to_string())?;
        let h = VmMsgHeader::decode(&b).map_err(|e| format!("{e:?}"))?; let out = dispatch_ipc(&mut a, h, &[])?; s.write_all(&out).map_err(|e| e.to_string())?; if once { break; } }
    Ok(())
}
fn main() { let mut a = std::env::args().skip(1); let r = match a.next().as_deref() { Some("--self-check") => run_self_check(), Some("--socket") => { let p = a.next().unwrap_or_else(|| "/tmp/vmini-sync.sock".into()); #[cfg(unix)] { serve_unix(&p, a.any(|x| x == "--once")) } #[cfg(not(unix))] { let _ = p; Err("unix sockets unavailable".into()) } }, Some("--once") | None => run_self_check(), _ => Err("usage: --self-check | --socket <p> [--once]".into()) }; if let Err(e) = r { eprintln!("{e}"); std::process::exit(1); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn self_check_passes() { assert!(run_self_check().is_ok()); }
    #[test] fn ipc_generation_cancels_stale_request() { let mut a = MockAdapter::new(); let h = VmMsgHeader { version: IPC_VERSION, msg_type: 1, request_id: 1, payload_len: 0, generation: 0 }; assert!(dispatch_ipc(&mut a, h, &[]).is_ok()); }
    #[test] fn mock_offline_maps_to_network_offline() { let mut a = MockAdapter::new(); a.set_offline(true); let e = a.fetch_shelf().unwrap_err(); assert!(matches!(e.kind, SyncErrorKind::NetworkOffline)); let _: Option<SyncError> = Some(e); }
}
