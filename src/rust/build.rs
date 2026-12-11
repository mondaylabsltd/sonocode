// Compiles the vendored ggwave (third_party/ggwave, MIT) into the crate.
fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/ggwave");
    let target = std::env::var("TARGET").unwrap_or_default();
    let mut b = cc::Build::new();
    b.cpp(true)
        .file(root.join("src/ggwave.cpp"))
        .include(root.join("include"))
        .include(root.join("src"))
        .define("GGWAVE_BUILD", None)
        .flag_if_supported("-std=c++11")
        .flag_if_supported("-w")
        .opt_level(2);
    if target.contains("android") {
        // the NDK's static C++ library: nothing extra to ship
        b.cpp_link_stdlib("c++_static");
        println!("cargo:rustc-link-lib=c++abi");
    }
    b.compile("ggwave");
    println!("cargo:rerun-if-changed={}", root.display());
}
