use clap::{Parser, Subcommand};
use std::path::{Path, PathBuf};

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

        Commands::Run { path } => {
            println!("Found project at {}", path.display());
        }

        Commands::Prep { path } => {
            println!("Found project at {}", path.display());
        }
    };

    Ok(())
}
