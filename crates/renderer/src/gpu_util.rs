use crate::error::GpuError;

use encase::{
    ShaderType, StorageBuffer,
    internal::{BufferMut, WriteInto},
};

struct WriteOnlyBuf<'a>(wgpu::WriteOnly<'a, [u8]>);

impl<'a> BufferMut for WriteOnlyBuf<'a> {
    fn capacity(&self) -> usize {
        self.0.len() * size_of::<u8>()
    }

    fn write_slice(&mut self, offset: usize, val: &[u8]) {
        self.0
            .slice(offset..offset + val.len())
            .copy_from_slice(val);
    }

    fn write<const N: usize>(&mut self, offset: usize, val: &[u8; N]) {
        self.write_slice(offset, val);
    }
}

/// not recommended to use for vertex buffers, since this follows
/// storage and uniform buffer alignment rules (std430)
pub fn storage_upload(
    queue: &wgpu::Queue,
    buffer: &wgpu::Buffer,
    data: &(impl ShaderType + WriteInto + ?Sized),
) -> Result<(), GpuError> {
    let mut view = queue
        .write_buffer_with(buffer, 0, data.size())
        .expect("failed to get write buffer view");

    let mut buffer = StorageBuffer::new(WriteOnlyBuf(view.slice(..)));
    buffer.write(data)?;

    Ok(())
}
