use vmini_core::Waveform;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MxcfbRect {
    pub top: u32,
    pub left: u32,
    pub width: u32,
    pub height: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MxcfbAltBufferData {
    pub phys_addr: u32,
    pub width: u32,
    pub height: u32,
    pub alt_update_region: MxcfbRect,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MxcfbUpdateData {
    pub update_region: MxcfbRect,
    pub waveform_mode: u32,
    pub update_mode: u32,
    pub update_marker: u32,
    pub temp: i32,
    pub flags: u32,
    pub dither_mode: i32,
    pub quant_bit: i32,
    pub alt_buffer_data: MxcfbAltBufferData,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MxcfbMarkerData {
    pub update_marker: u32,
    pub collision_test: u32,
}

pub const WF_DU: u32 = 1;
pub const WF_GC16: u32 = 2;
pub const WF_GL16: u32 = 5;
pub const WF_DU4: u32 = 7;
pub const UPDATE_MODE_PARTIAL: u32 = 0;
pub const UPDATE_MODE_FULL: u32 = 1;
pub const TEMP_USE_AMBIENT: i32 = 0x1000;

pub const MXCFB_SEND_UPDATE: u32 =
    (1u32 << 30) | ((core::mem::size_of::<MxcfbUpdateData>() as u32) << 16) | ((b'F' as u32) << 8) | 0x2E;
pub const MXCFB_WAIT_FOR_UPDATE_COMPLETE: u32 =
    (3u32 << 30) | ((core::mem::size_of::<MxcfbMarkerData>() as u32) << 16) | ((b'F' as u32) << 8) | 0x2F;
pub const FBIOGET_VSCREENINFO: u32 = 0x4600;
pub const FBIOGET_FSCREENINFO: u32 = 0x4602;

pub fn waveform_to_mxc(w: Waveform) -> u32 {
    match w {
        Waveform::Du => WF_DU,
        Waveform::Gc16 => WF_GC16,
        Waveform::Gl16 => WF_GL16,
        Waveform::Du4 => WF_DU4,
    }
}

