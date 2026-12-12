use lanpath_theme::{
    CustomPalette, ThemeId, color_pairs,
    oklch::{color_to_hex, color_to_oklch, contrast, oklch, rgb_hex},
    palette,
};
use std::collections::BTreeMap;

#[test]
fn paired_roles_are_unique_and_readable() {
    for id in ThemeId::ALL {
        for seed in [
            CustomPalette::default(),
            CustomPalette::deserialize("#ffffff,#ffff00,#101010,#ffffff"),
            CustomPalette::deserialize("#000000,#ff00aa,#ffffff,#cccccc"),
        ] {
            let pairs: Vec<_> = color_pairs(id, seed).collect();
            for dark in [false, true] {
                let raw = palette(id, seed, dark);
                let map: BTreeMap<_, _> = raw.iter().copied().collect();
                assert_eq!(map.len(), raw.len());
                assert_eq!(map.len(), pairs.len());
                for &(key, l, d) in &pairs {
                    assert_eq!(map[key], if dark { d } else { l });
                }
                assert_eq!(map["modal-scrim"].a, 0.45);
                for surface in ["background", "card", "popover", "sidebar"] {
                    for (role, min) in [
                        ("foreground", 4.5),
                        ("muted-foreground", 4.5),
                        ("ring", 3.),
                        ("input", 3.),
                    ] {
                        assert!(
                            contrast(map[role], map[surface]) >= min,
                            "{id:?} {dark} {role} {surface}"
                        );
                    }
                }
                for action in ["primary", "secondary", "accent", "destructive"] {
                    for state in ["", "-hover", "-active"] {
                        let key = format!("{action}{state}");
                        assert!(
                            contrast(map[key.as_str()], map[format!("{key}-foreground").as_str()])
                                >= 4.5,
                            "{id:?} {dark} {key}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn preset_primary_values_and_color_roundtrips() {
    for (id, light, dark) in [
        (ThemeId::Lanpath, 0x292d63, 0xa8b4f4),
        (ThemeId::Ocean, 0x245db5, 0xa9ccff),
        (ThemeId::Teal, 0x0f766e, 0x0f766e),
    ] {
        let (_, l, d) = color_pairs(id, Default::default())
            .find(|p| p.0 == "primary")
            .unwrap();
        assert_eq!((l, d), (rgb_hex(light), rgb_hex(dark)));
        for color in [l, d] {
            let c = color_to_oklch(color);
            assert_eq!(color_to_hex(oklch(c.l, c.c, c.h)), color_to_hex(color));
        }
    }
}
