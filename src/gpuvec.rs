use bytemuck::{Pod, Zeroable};
use glam::Vec4;

/// no 16 byte alignment non simd vec4 for packed alignment in gpu data structs
/// specifically vertex data where there is no specific alignment rules
///
/// [`glam::Vec4`] is aligned by 16 bytes for simd, so it doesnt fit well in
/// vertex buffer structs
#[repr(transparent)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct GpuVec4(pub [f32; 4]);

impl GpuVec4 {
    #[inline]
    pub fn x(&self) -> f32 {
        self.0[0]
    }

    #[inline]
    pub fn y(&self) -> f32 {
        self.0[1]
    }

    #[inline]
    pub fn z(&self) -> f32 {
        self.0[2]
    }

    #[inline]
    pub fn w(&self) -> f32 {
        self.0[3]
    }
}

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

pub fn gpuvec4(x: f32, y: f32, z: f32, w: f32) -> GpuVec4 {
    GpuVec4([x, y, z, w])
}
