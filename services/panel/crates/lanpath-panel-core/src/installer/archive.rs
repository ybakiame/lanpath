use super::*;

pub(super) fn validate_archive(archive: &Path, asset: &str) -> PanelResult<()> {
    let meta = std::fs::metadata(archive)?;
    if meta.len() < 1024 * 1024 {
        let preview = std::fs::read(archive)
            .ok()
            .map(|b| String::from_utf8_lossy(&b[..b.len().min(200)]).to_string())
            .unwrap_or_default();
        return Err(PanelError::Core(format!(
            "downloaded archive {} is suspiciously small ({} bytes): {}",
            asset,
            meta.len(),
            preview
        )));
    }

    let mut magic = [0u8; 4];
    {
        use std::io::Read;
        let mut f = std::fs::File::open(archive)?;
        f.read_exact(&mut magic)
            .map_err(|e| PanelError::Core(format!("failed to read archive magic: {}", e)))?;
    }
    let ok = if asset.ends_with(".zip") {
        magic.starts_with(b"PK")
    } else {
        // .tar.gz and .gz both start with the gzip magic
        magic.starts_with(b"\x1f\x8b")
    };
    if !ok {
        return Err(PanelError::Core(format!(
            "downloaded archive {} has unexpected magic bytes {:02x?}",
            asset, magic
        )));
    }
    Ok(())
}
