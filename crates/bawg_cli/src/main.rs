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
    New { path: PathBuf },

    /// runs a project
    Run { path: PathBuf },

    /// generates engine compatible .glb files from .gltf files for a project
    Prep { path: PathBuf },
}

fn is_project(path: &Path) -> bool {
    path.exists() && path.is_dir() && path.join(".bawg").is_dir()
}

fn main() -> Result<(), std::io::Error> {
    let cli = Cli::parse();

    match cli.command {
        Commands::New { path } => {
            std::fs::create_dir_all(path.join(".bawg"))?;

            println!("Created project at {}", path.display());
        }

        Commands::Run { path } => {
            if !is_project(&path) {
                panic!("Path is not a project");
            }

            println!("Found project at {}", path.display());
        }

        Commands::Prep { path } => {
            if !is_project(&path) {
                panic!("Path is not a project");
            }

            println!("Found project at {}", path.display());
        }
    };

    Ok(())
}
