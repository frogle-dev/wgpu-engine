use std::path::Path;

use gltf::Gltf;

pub fn load(path: impl AsRef<Path>) -> Result<(), gltf::Error> {
    let gltf = Gltf::open(path)?;

    Ok(())
}
