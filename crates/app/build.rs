use std::path::PathBuf;
use std::process::Command;

const ASSETS: &str = "../../assets";

fn main() {
    println!("cargo::rerun-if-changed={ASSETS}");
    let target =
        PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("serch.gresource");
    let done = Command::new("glib-compile-resources")
        .arg(format!("--sourcedir={ASSETS}"))
        .arg(format!("--target={}", target.display()))
        .arg(format!("{ASSETS}/serch.gresource.xml"))
        .status()
        .expect("glib-compile-resources vem com o glib2");
    assert!(done.success(), "glib-compile-resources falhou");
}
