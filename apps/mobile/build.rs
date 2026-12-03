//! Verify synchronized product version and configure 16 KB ELF alignment on Android.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=../../mobile/VERSION");
    let version = std::env::var("CARGO_PKG_VERSION")?;
    if version != include_str!("../../mobile/VERSION").trim() {
        return Err(
            "Product version mismatch; run python3 scripts/version.py --product mobile --set VERSION".into(),
        );
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        println!("cargo:rustc-link-arg-cdylib=-Wl,-z,max-page-size=16384");
        println!("cargo:rustc-link-arg-cdylib=-Wl,-z,common-page-size=16384");
    }
    Ok(())
}
