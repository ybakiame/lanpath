#!/usr/bin/env python3
"""Synchronize Lanpath product versions without resolving or updating dependencies."""
import argparse
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent.parent
PATTERN = r"0\.[1-9][0-9]*\.(?:0|[1-9][0-9]*)-rc\.[1-9][0-9]*"
PRODUCTS = {
    "desktop": ("apps/desktop", "lanpath", "VERSION", "v"),
    "mobile": ("apps/mobile", "lanpath-mobile", "mobile/VERSION", "mobile/v"),
}


def synchronized(version, product="desktop"):
    app, package, canonical, _ = PRODUCTS[product]
    changes = {ROOT / canonical: version + "\n"}
    manifest = ROOT / app / "Cargo.toml"
    content, count = re.subn(
        r'(\[package\]\n[^\[]*?^version\s*=\s*)"[^"]+"',
        lambda match: match[1] + f'"{version}"',
        manifest.read_text(),
        count=1,
        flags=re.M,
    )
    if count != 1:
        raise ValueError(f"Missing version in {manifest}")
    changes[manifest] = content
    config = ROOT / app / "nsh.json"
    if config.exists():
        document = json.loads(config.read_text())
        document["version"] = version
        changes[config] = json.dumps(document, ensure_ascii=False, indent=2) + "\n"
    lockfile = ROOT / app / "Cargo.lock"
    pattern = rf'(\[\[package\]\]\nname = "{package}"\nversion = )"[^"]+"'
    content, count = re.subn(pattern, lambda match: match[1] + f'"{version}"', lockfile.read_text())
    if count != 1:
        raise ValueError(f"Missing {package} in {lockfile}")
    changes[lockfile] = content
    return changes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--product", choices=PRODUCTS, default="desktop")
    parser.add_argument("--set", metavar="VERSION", help="set an explicit 0.x.y-rc.N version and synchronize manifests/lock entries")
    parser.add_argument("--check", action="store_true", help="verify consistency without writing files")
    parser.add_argument("--tag", help="also verify the proposed product Git tag (does not create it)")
    args = parser.parse_args()
    if args.set and args.check:
        parser.error("--set and --check are mutually exclusive")
    _, _, source, prefix = PRODUCTS[args.product]
    canonical = ROOT / source
    version = args.set or canonical.read_text().strip()
    if not re.fullmatch(PATTERN, version):
        parser.error("current release series requires 0.x.y-rc.N with no leading zeros")
    # Windows VS_FIXEDFILEINFO has four unsigned 16-bit fields.
    numbers = re.split(r"[.-]", version)
    if any(int(numbers[i]) > 65535 for i in (0, 1, 2, 4)):
        parser.error("Windows version fields must fit unsigned 16-bit values")
    if args.tag and args.tag != f"{prefix}{version}":
        parser.error(f"tag must be {prefix}{version}")
    changes = synchronized(version, args.product)
    drift = [str(p.relative_to(ROOT)) for p, value in changes.items() if not p.exists() or p.read_text() != value]
    if args.check or not args.set:
        if drift:
            print("Version mismatch: " + ", ".join(drift), file=sys.stderr)
            return 1
    else:
        for path, value in changes.items():
            if not path.exists() or path.read_text() != value:
                path.write_text(value)
    print(version)
    return 0


if __name__ == "__main__":
    sys.exit(main())
