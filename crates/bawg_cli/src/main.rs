use clap::{Parser, Subcommand};
use std::{path::PathBuf, process::Command};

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
        #[arg(value_parser = validate_project)]
        path: PathBuf,

        /// Custom path to Cargo.toml (useful for when Cargo.toml isnt in project directory)
        #[arg(short, long)]
        manifest: Option<PathBuf>,
    },

    /// generates engine compatible .glb files from .gltf files for a project
    Prep {
        /// Path to the project to prep
        #[arg(value_parser = validate_project)]
        path: PathBuf,
    },
}

fn validate_project(s: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(s);

    if !path.exists() {
        return Err(format!("Path '{}' doesnt exist", s));
    }

    if !path.is_dir() {
        return Err(format!("Path '{}' isnt a directory", s));
    }

    if !path.join(".bawg").is_dir() {
        return Err(format!(
            "Path '{}' isnt a bawg project (no .bawg directory)",
            s
        ));
    }

    Ok(path)
}

fn main() -> Result<(), std::io::Error> {
    let cli = Cli::parse();

    match cli.command {
        Commands::New { path } => {
            std::fs::create_dir_all(path.join(".bawg"))?;

            println!("Created project at {}", path.display());
        }

        Commands::Run { path, manifest } => {
            let project_dir = path.canonicalize()?;

            let manifest_path = match manifest {
                Some(custom) => custom.canonicalize()?,
                None => project_dir.join("Cargo.toml"),
            };

            if !manifest_path.is_file() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    format!("Couldnt find Cargo.toml at {}", manifest_path.display()),
                ));
            }

            let mut cmd = Command::new("cargo");
            cmd.arg("run")
                .arg("--manifest-path")
                .arg(&manifest_path)
                .current_dir(&project_dir);

            let is_example = project_dir
                .parent()
                .and_then(|p| p.file_name())
                .is_some_and(|name| name == "examples");

            if is_example {
                if let Some(example_name) = project_dir.file_name() {
                    cmd.arg("--example").arg(example_name);
                }
            }

            let status = cmd.status()?;
            println!("Exited with: {status}");
            println!("Ran project at {}", path.display());
        }

        Commands::Prep { path } => {
            println!("Prepped project at {}", path.display());
        }
    };

    Ok(())
}
