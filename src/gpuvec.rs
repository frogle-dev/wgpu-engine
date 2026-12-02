use bytemuck::{Pod, Zeroable};
use glam::Vec4;

/// unpadded non simd vec4 for convenient alignment in gpu data structs
/// specifically vertex data where there is no specific padding rules
#[repr(transparent)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct GpuVec4(pub [f32; 4]);

impl From<Vec4> for GpuVec4 {
    fn from(value: Vec4) -> Self {
        Self(value.to_array())
    }
}

impl From<GpuVec4> for Vec4 {
    fn from(value: GpuVec4) -> Self {
        Self::from_array(value.0)
    }
}
