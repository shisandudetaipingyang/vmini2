pub mod ipc;
pub mod types;
pub use ipc::*;
pub use types::*;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rect_clip_union() {
        assert_eq!(Rect::new(1000, 1400, 200, 100).clamp_to_panel(), Rect::new(1000, 1400, 72, 48));
        assert_eq!(Rect::new(1, 2, 3, 4).union(Rect::new(2, 4, 5, 6)), Rect::new(1, 2, 6, 8));
    }
    #[test]
    fn header_roundtrip() {
        let h = VmMsgHeader { version: IPC_VERSION, msg_type: 7, request_id: 9, payload_len: 42, generation: 11 };
        assert_eq!(VmMsgHeader::decode(&h.encode()), Ok(h));
    }
    #[test]
    fn header_errors() {
        let mut b = [0u8; HEADER_LEN]; b[0] = 2;
        assert_eq!(VmMsgHeader::decode(&b), Err(IpcError::UnsupportedVersion(2)));
        assert_eq!(VmMsgHeader::decode(&b[..3]), Err(IpcError::Truncated));
        b[0] = 1; b[8..12].copy_from_slice(&(MAX_PAYLOAD_LEN + 1).to_le_bytes());
        assert_eq!(VmMsgHeader::decode(&b), Err(IpcError::PayloadTooLarge(MAX_PAYLOAD_LEN + 1)));
    }
}
