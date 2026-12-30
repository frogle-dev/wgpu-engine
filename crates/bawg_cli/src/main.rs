use anyhow::{Context, Result, anyhow, bail, ensure};
use clap::{Parser, Subcommand};
use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    process::Command,
    str::FromStr,
};
use tempfile::tempdir;
use walkdir::WalkDir;
use which::which;

#[derive(Clone)]
pub struct Project(PathBuf);

impl Project {
    /// TODO: create Cargo.toml for project
    /// TODO: dont depend on .bawg/cache and .bawg/cooked etc on existing
    /// TODO: add a way to do a .ignore config to not cook specific assets
    pub fn new(path: &PathBuf) -> Result<Self> {
        if path.is_file() {
            bail!(
                "Found file at {}, the path must be an existing directory or not exist",
                path.display()
            );
        }

        let project = Self(path.to_path_buf());
        fs::create_dir_all(project.cooked_dir())?;
        fs::create_dir_all(project.assets_dir())?;
        fs::create_dir_all(project.cache_dir())?;

        Ok(project)
    }

    pub fn root(&self) -> &PathBuf {
        &self.0
    }

    pub fn bawg_dir(&self) -> PathBuf {
        self.0.join(".bawg")
    }

    pub fn cooked_dir(&self) -> PathBuf {
        self.bawg_dir().join("cooked")
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.bawg_dir().join("cache")
    }

    pub fn assets_dir(&self) -> PathBuf {
        self.0.join("assets")
    }

    pub fn default_manifest(&self) -> PathBuf {
        self.0.join("Cargo.toml")
    }

    pub fn canonicalize(&self) -> Result<Self> {
        Ok(Self(self.root().canonicalize()?))
    }
}

impl FromStr for Project {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        let path = PathBuf::from(s);

        let bail =
            |m: &str| -> Result<Self> { bail!("Path '{s}' is an invalid bawg project: {m}") };

        if !path.exists() {
            return bail("path doesnt exist");
        }

        if !path.is_dir() {
            return bail("path isnt a directory");
        }

        let project = Self(path);
        if !project.cooked_dir().is_dir() {
            return bail("invalid .bawg directory");
        }

        if !project.assets_dir().is_dir() {
            return bail("invalid assets directory");
        }

        if !project.cache_dir().is_dir() {
            return bail("invalid cache directory");
        }

        Ok(project)
    }
}

#[derive(Parser)]
#[command(name = "bawg", version, about, arg_required_else_help = true)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// creates a new project, creates new directories if necessary
    New {
        /// Path to the new project
        path: PathBuf,
    },

    /// runs a project
    Run {
        /// Path to the project to run
        project: Project,

        /// Custom path to Cargo.toml (useful for when Cargo.toml isnt in project directory)
        #[arg(short, long)]
        manifest: Option<PathBuf>,
    },

    /// generates engine compatible .glb files from .gltf files for a project
    Cook {
        /// Path to the project to prep
        project: Project,

        #[arg(short, long)]
        max_texture_size: u32,
    },
}

fn run(cmd: &mut Command) -> Result<()> {
    let status = cmd
        .status()
        .with_context(|| format!("failed to start {cmd:?}"))?;

    ensure!(status.success(), "{cmd:?} exited with {status}");

    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::New { path } => {
            let project = Project::new(&path)?;
            println!("Created project at {}", project.root().display());
        }

        Commands::Run { project, manifest } => {
            let project = project.canonicalize()?;

            let manifest = match manifest {
                Some(custom) => custom.canonicalize()?,
                None => project.default_manifest(),
            };

            if !manifest.is_file() {
                return Err(anyhow!("Couldnt find Cargo.toml at {}", manifest.display()));
            }

            let mut cmd = Command::new("cargo");
            cmd.arg("run")
                .arg("--manifest-path")
                .arg(&manifest)
                .current_dir(&project.root());

            let is_example = project
                .root()
                .parent()
                .and_then(|p| p.file_name())
                .is_some_and(|name| name == "examples");

            if is_example {
                if let Some(example_name) = project.root().file_name() {
                    cmd.arg("--example").arg(example_name);
                }
            }

            run(&mut cmd)?;

            println!("Ran project at {}", project.root().display());
        }

        Commands::Cook {
            project,
            max_texture_size,
        } => {
            let ktx_tools = which("ktx").context("ktx binary not found, install ktx-tools")?;

            let gltf_transform = project.cache_dir().join("node_modules/.bin/gltf-transform");

            if !gltf_transform.exists() {
                run(Command::new("npm")
                    .arg("install")
                    .arg("--prefix")
                    .arg(project.cache_dir())
                    .arg("@gltf-transform/cli"))?;
            }

            // temp dir for intermediate conversion files
            let temp = tempdir()?;

            for entry in WalkDir::new(project.assets_dir()) {
                let entry = entry?;
                let src = entry.path();

                if !entry.file_type().is_file() {
                    continue;
                }

                let rel = src.strip_prefix(&project.assets_dir())?;

                let ext = src
                    .extension()
                    .and_then(OsStr::to_str)
                    .map(str::to_lowercase);

                // type: (type of asset, Path to cooked asset)
                let cooked_info: Option<(&str, PathBuf)> = match ext.as_deref() {
                    Some("gltf") | Some("glb") => {
                        let dst = project.cooked_dir().join(rel).with_extension("glb");
                        if let Some(parent) = dst.parent() {
                            fs::create_dir_all(parent)?;
                        }

                        cook_model(&gltf_transform, src, &dst, temp.path(), max_texture_size)?;

                        Some(("3D model", dst))
                    }

                    Some("png") | Some("exr") => {
                        let dst = project.cooked_dir().join(rel).with_extension("ktx2");
                        if let Some(parent) = dst.parent() {
                            fs::create_dir_all(parent)?;
                        }

                        cook_texture(&ktx_tools, src, &dst, max_texture_size)?;

                        Some(("texture", dst))
                    }

                    _ => None,
                };

                if let Some(info) = cooked_info {
                    println!(
                        "Cooked {}: {} -> {}",
                        info.0,
                        rel.display(),
                        info.1.display()
                    );
                }
            }

            println!("Cooked project at {}", project.root().display());
        }
    };

    Ok(())
}

fn cook_model(
    gltf_transform_bin: &Path,
    src: &Path,
    dst: &Path,
    temp: &Path,
    max_size: u32,
) -> Result<()> {
    let resized = temp.join("resized.glb");
    let uastc = temp.join("uastc.glb");
    let max_size = max_size.to_string();

    run(Command::new(gltf_transform_bin)
        .arg("resize")
        .arg(src)
        .arg(&resized)
        .args(["--width", &max_size, "--height", &max_size]))?;

    // UASTC encoding is higher quality for material data to prevent artifacts
    run(Command::new(gltf_transform_bin)
        .arg("uastc")
        .arg(resized)
        .arg(&uastc)
        .args([
            "--slots",
            "{normalTexture,occlusionTexture,metallicRoughnessTexture}",
        ])
        .args(["--level", "2"])
        .args(["--rdo", "--rdo-lambda", "4"])
        .args(["--zstd", "18"]))?;

    // ETC1S encoding compresses much smaller for color textures and the remaining textures
    run(Command::new(gltf_transform_bin)
        .arg("etc1s")
        .arg(uastc)
        .arg(dst)
        .args(["--quality", "255"]))?;

    Ok(())
}

/// src must be a png, exr or raw image file
/// dst is a ktx2 image file
fn cook_texture(ktx_tools_bin: &Path, src: &Path, dst: &Path, max_size: u32) -> Result<()> {
    let max_size = max_size.to_string();

    run(Command::new(ktx_tools_bin)
        .arg("create")
        .args(["--format", "R8G8B8A8_SRGB"])
        .args(["--assign-tf", "srgb"])
        .args(["--assign-primaries", "bt709"])
        .args(["--encode", "basis-lz", "--qlevel", "255"])
        .args(["--width", &max_size, "--height", &max_size])
        .arg("--generate-mipmap")
        .arg(src)
        .arg(dst))?;

    Ok(())
}
