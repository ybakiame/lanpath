//! Core process spawn path absolutization.

use std::path::{Path, PathBuf};

/// Absolutize a path against the process current directory.
///
/// Resolve the binary and configuration paths before sing-box changes its working directory.
pub(super) fn absolutize(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
    }
}

#[cfg(test)]
mod path_tests {
    use super::absolutize;
    use std::path::Path;

    #[test]
    fn absolutize_keeps_absolute_paths() {
        #[cfg(windows)]
        let abs = Path::new(r"C:\data\cores\sing-box.exe");
        #[cfg(not(windows))]
        let abs = Path::new("/data/cores/sing-box");
        assert_eq!(absolutize(abs), abs);
    }

    #[test]
    fn absolutize_resolves_relative_against_cwd() {
        let cwd = std::env::current_dir().unwrap();
        let got = absolutize(Path::new(".lanpath-panel-client"));
        assert!(got.is_absolute());
        assert_eq!(got, cwd.join(".lanpath-panel-client"));
    }
}
