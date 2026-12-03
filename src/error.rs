use thiserror::Error;

#[derive(Error, Debug)]
pub enum GpuError {
    #[error("failed creating wgpu surface")]
    CreateSurface(#[from] wgpu::CreateSurfaceError),

    #[error("failed requesting wgpu adapter")]
    RequestAdapter(#[from] wgpu::RequestAdapterError),

    #[error("failed requesting wgpu device")]
    RequestDevice(#[from] wgpu::RequestDeviceError),

    #[error("failed to get mapped range from buffer")]
    MapRange(#[from] wgpu::MapRangeError),

    #[error("failed to map buffer")]
    Map(#[from] wgpu::BufferAsyncError),

    #[error("device poll failed")]
    Poll(#[from] wgpu::PollError),

    #[error("buffer map callback never reported back")]
    CallbackDropped(#[from] flume::RecvError),

    #[error("failed starting winit event loop")]
    EventLoop(#[from] winit::error::EventLoopError),

    #[error("failed to write to encase staging buffer")]
    Encase(#[from] encase::internal::Error),

    #[error("wgpu current surface texture lost")]
    LostDevice,

    #[error("size of data is 0")]
    SizeZero,
}
