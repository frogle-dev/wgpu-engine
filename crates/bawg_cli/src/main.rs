use std::{ffi::OsStr, path::Path};

fn print_help() {
    println!("
HELP bawg 

bawg help - prints help info
bawg new [path/to/create] - creates a new project, creates new directories if necessary
bawg prep [path/to/project] - path to project in order to generate engine compatible .glb files from .gltf files
    ");
}

fn is_project(path: &Path) -> bool {
    path.exists() && path.is_dir() && path.join(".bawg").is_dir()
}

fn main() -> Result<(), std::io::Error> {
    let mut args = std::env::args().skip(1);

    let cmd = (args.next(), args.next());

    match (cmd.0.as_deref(), cmd.1.as_deref()) {
        (Some("help"), None) => {
            print_help();
        }

        (Some("new"), Some(p)) => {
            let path = Path::new(p).join(".bawg");

            std::fs::create_dir_all(path)?;

            println!("Created project at {}", p);
        }

        (Some("prep"), Some(p)) => {
            let path = Path::new(p);

            if !is_project(path) {
                panic!("Path is not a project");
            }

            println!("Found project at {}", p);
        }

        (None, _) => {
            eprintln!("Must take at least 1 argument \n");
            print_help();
        }

        _ => {
            eprintln!("Arguments passed in dont exist \n");
            print_help();
        }
    };

    Ok(())
}
