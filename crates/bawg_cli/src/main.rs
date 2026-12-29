use anyhow::{Result, anyhow, bail};
use clap::{Parser, Subcommand};
use std::{ffi::OsStr, fs, path::PathBuf, process::Command, str::FromStr};
use walkdir::WalkDir;

#[derive(Clone)]
pub struct Project(PathBuf);

impl Project {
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

        Ok(project)
    }

    pub fn root(&self) -> &PathBuf {
        &self.0
    }

    pub fn cooked_dir(&self) -> PathBuf {
        self.0.join(".bawg").join("cooked")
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
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::New { path } => {
            let project = Project::new(&path);
            println!("Created project at {}", path.display());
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

            let status = cmd.status()?;
            println!("Exited with: {status}");
            println!("Ran project at {}", project.root().display());
        }

        Commands::Cook { project } => {
            for entry in WalkDir::new(project.assets_dir())
                .into_iter()
                .filter_map(|e| e.ok())
            {
                if entry.file_type().is_file()
                    && entry.path().extension() == Some(OsStr::new("gltf"))
                {}
            }

            println!("Cooked project at {}", project.root().display());
        }
    };

    Ok(())
}
