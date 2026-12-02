use std::{env,fs,path::PathBuf};
fn main() {
    for series in ["who2006","cdc2000","who2007"] { bundle(series); }
}
fn bundle(series:&str) {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("tables").join(series);
    println!("cargo:rerun-if-changed={}", root.display());
    let mut source = String::from("&[\n");
    for line in fs::read_to_string(root.join("SHA256SUMS")).unwrap().lines() {
        let (hash,name) = line.split_once("  ").unwrap();
        let path = root.join(name);
        source.push_str(&format!("({name:?}, {hash:?}, include_bytes!({path:?})),\n"));
    }
    source.push(']');
    fs::write(PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(format!("{series}.rs")),source).unwrap();
}
