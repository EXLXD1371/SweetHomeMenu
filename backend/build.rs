use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{env, fs, path::PathBuf};

fn main() {
    let catalog_path = "../content/catalog.json";
    println!("cargo:rerun-if-changed={catalog_path}");
    let catalog: Value = serde_json::from_slice(&fs::read(catalog_path).unwrap()).unwrap();
    let legacy_path = "../content/legacy-png-sha256.json";
    println!("cargo:rerun-if-changed={legacy_path}");
    let legacy: Value = serde_json::from_slice(&fs::read(legacy_path).unwrap()).unwrap();
    let mut entries = String::from("&[\n");
    let mut thumbnails = String::from("&[\n");
    for dish in catalog["dishes"].as_array().unwrap() {
        let id = dish["id"].as_u64().unwrap();
        let name = dish["name"].as_str().unwrap();
        let original = format!("../content/images/{id}.jpg");
        let thumbnail = format!("../content/images-s/{id}~1.jpg");
        println!("cargo:rerun-if-changed={original}");
        println!("cargo:rerun-if-changed={thumbnail}");
        let bytes = fs::read(&original).unwrap();
        assert!(
            bytes.starts_with(&[0xff, 0xd8, 0xff]) && bytes.len() <= 500_000,
            "{original}"
        );
        let digest = Sha256::digest(bytes);
        let legacy_reference = match legacy[id.to_string()].as_str() {
            Some(hash) => {
                assert!(hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit()));
                format!("Some(\"images/{hash}.png\")")
            }
            None => "None".to_string(),
        };
        thumbnails.push_str(&format!(
            "CatalogArt {{ id: {id}, reference: \"images/{digest:x}.jpg\", legacy_reference: {legacy_reference}, thumbnail: include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{thumbnail}\")) }},\n"
        ));
        if dish["category"] != "水果" {
            continue;
        }
        entries.push_str(&format!(
            "FruitArt {{ name: {name:?}, reference: \"images/{digest:x}.jpg\", original: include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{original}\")) }},\n"
        ));
    }
    entries.push(']');
    thumbnails.push(']');
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("catalog_art.rs"),
        thumbnails,
    )
    .unwrap();
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("fruit_art.rs"),
        entries,
    )
    .unwrap();
}
