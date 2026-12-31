use std::{env, fs, path::PathBuf};
fn main() {
    let root = PathBuf::from("../../apps/web/dist");
    println!("cargo:rerun-if-changed=../../apps/web/dist");
    println!("cargo:rerun-if-changed=../../apps/web/dist/assets");
    let mut code =
        String::from("fn web(path:&str)->Option<(&'static str,&'static [u8])>{match path {\n");
    for dir in [root.clone(), root.join("assets")] {
        if !dir.exists() {
            continue;
        }
        for file in fs::read_dir(dir).unwrap() {
            let path = file.unwrap().path();
            let mime = match path.extension().and_then(|s| s.to_str()) {
                Some("html") => "text/html; charset=utf-8",
                Some("js") => "text/javascript",
                Some("css") => "text/css",
                _ => continue,
            };
            println!("cargo:rerun-if-changed={}", path.display());
            let key = path
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            code.push_str(&format!(
                "{key:?}=>Some(({mime:?},include_bytes!({:?}))),\n",
                path.canonicalize().unwrap()
            ));
        }
    }
    code.push_str("_=>None}}");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("web.rs"),
        code,
    )
    .unwrap();
}
