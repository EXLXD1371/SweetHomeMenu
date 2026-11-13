//! Developer utility. Production will call Database::open from Tauri setup.
use sweethome_core::database::Database;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let directory = args
        .next()
        .ok_or("usage: cargo run -p sweethome-core --example init_db -- <data-directory>")?;
    if args.next().is_some() {
        return Err("expected exactly one data directory".into());
    }
    let db = Database::open(directory)?;
    println!("Database: {}\n{:#?}", db.path().display(), db.status()?);
    Ok(())
}
