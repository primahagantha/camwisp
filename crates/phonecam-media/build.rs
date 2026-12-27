fn main() {
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=src/mf_decode.cpp");
        cc::Build::new()
            .cpp(true)
            .std("c++17")
            .file("src/mf_decode.cpp")
            .compile("camwisp_decode");
        for lib in [
            "mfplat",
            "mfuuid",
            "wmcodecdspuuid",
            "d3d11",
            "ole32",
            "oleaut32",
        ] {
            println!("cargo:rustc-link-lib={lib}");
        }
    }
}
