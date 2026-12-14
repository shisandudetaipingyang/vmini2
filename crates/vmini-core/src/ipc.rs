pub const IPC_VERSION: u16 = 1;
pub const HEADER_LEN: usize = 20;
pub const MAX_PAYLOAD_LEN: u32 = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VmMsgHeader { pub version: u16, pub msg_type: u16, pub request_id: u32, pub payload_len: u32, pub generation: u64 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IpcError { Truncated, UnsupportedVersion(u16), PayloadTooLarge(u32) }

impl VmMsgHeader {
    pub fn encode_into(&self, dst: &mut [u8; HEADER_LEN]) {
        dst[0..2].copy_from_slice(&self.version.to_le_bytes());
        dst[2..4].copy_from_slice(&self.msg_type.to_le_bytes());
        dst[4..8].copy_from_slice(&self.request_id.to_le_bytes());
        dst[8..12].copy_from_slice(&self.payload_len.to_le_bytes());
        dst[12..20].copy_from_slice(&self.generation.to_le_bytes());
    }
    pub fn encode(&self) -> [u8; HEADER_LEN] { let mut dst = [0; HEADER_LEN]; self.encode_into(&mut dst); dst }
    pub fn decode(src: &[u8]) -> Result<Self, IpcError> {
        if src.len() < HEADER_LEN { return Err(IpcError::Truncated); }
        let version = u16::from_le_bytes([src[0], src[1]]);
        if version != IPC_VERSION { return Err(IpcError::UnsupportedVersion(version)); }
        let payload_len = u32::from_le_bytes([src[8], src[9], src[10], src[11]]);
        if payload_len > MAX_PAYLOAD_LEN { return Err(IpcError::PayloadTooLarge(payload_len)); }
        Ok(Self { version, msg_type: u16::from_le_bytes([src[2], src[3]]), request_id: u32::from_le_bytes([src[4], src[5], src[6], src[7]]), payload_len, generation: u64::from_le_bytes([src[12], src[13], src[14], src[15], src[16], src[17], src[18], src[19]]) })
    }
}
