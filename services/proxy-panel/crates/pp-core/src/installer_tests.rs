use super::*;

#[test]
fn github_tag_normalizes_version_strings() {
    assert_eq!(github_tag("v1.14.0-alpha.43"), "v1.14.0-alpha.43");
    assert_eq!(github_tag("1.14.0-alpha.43"), "v1.14.0-alpha.43");
    assert_eq!(github_tag("v25.6.8"), "v25.6.8");
    assert_eq!(github_tag("25.6.8"), "v25.6.8");
}

#[test]
fn asset_names_are_well_formed() {
    for (ct, version) in [
        (CoreType::SingBox, "v1.11.0"),
        (CoreType::Mihomo, "v1.19.28"),
    ] {
        let (asset, _) = asset_name(ct, version).unwrap();
        assert!(asset.ends_with(".zip") || asset.ends_with(".gz"));
    }
}
