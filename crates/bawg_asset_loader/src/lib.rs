use std::path::Path;

use gltf::Gltf;

pub fn load(path: impl AsRef<Path>) -> Result<(), gltf::Error> {
    let gltf = Gltf::open(path)?;
    for scene in gltf.scenes() {
        for node in scene.nodes() {
            let mesh = node.mesh();
            let transform = node.transform();
        }
    }

    Ok(())
}
