fn main() {
    // Track newly added and removed files as well as changes to embedded bytes.
    println!("cargo::rerun-if-changed=assets");
}
