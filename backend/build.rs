use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{env, fs, path::PathBuf};

fn main() {
    let catalog_path = "../content/catalog.json";
    println!("cargo:rerun-if-changed={catalog_path}");
    let catalog: Value = serde_json::from_slice(&fs::read(catalog_path).unwrap()).unwrap();
    let mut entries = String::from("&[\n");
    for dish in catalog["dishes"].as_array().unwrap() {
        if dish["category"] != "水果" {
            continue;
        }
        let id = dish["id"].as_u64().unwrap();
        let name = dish["name"].as_str().unwrap();
        let original = format!("../content/images/{id}.png");
        let thumbnail = format!("../content/images-s/{id}~1.jpg");
        println!("cargo:rerun-if-changed={original}");
        println!("cargo:rerun-if-changed={thumbnail}");
        let digest = Sha256::digest(fs::read(&original).unwrap());
        entries.push_str(&format!(
            "FruitArt {{ name: {name:?}, reference: \"images/{digest:x}.png\", original: include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{original}\")), thumbnail: include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{thumbnail}\")) }},\n"
        ));
    }
    entries.push(']');
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("fruit_art.rs"),
        entries,
    )
    .unwrap();
}
