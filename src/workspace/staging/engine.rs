//! Helpers behind `rgit mv` that touch the working tree: recognising and performing a
//! case-only rename on a case-insensitive filesystem (Windows/NTFS, macOS APFS by default).

use anyhow::{Context, Result};
use std::fs;
use std::path::Path;

/// Whether two repository paths differ only in letter case (`docs/rules.md` and
/// `docs/RULES.md`): equal when lowercased, different as written.
// Used by `is_case_only_rename`.
pub fn differs_only_in_case(a: &str, b: &str) -> bool {
    a != b && a.to_lowercase() == b.to_lowercase()
}

/// Whether moving `src` to `dest` only changes the letter case of a file that `dest` already
/// names on disk: the paths differ only in case, `dest` resolves to something, and the
/// directory has no entry spelled exactly like `dest` (so it resolves through case folding,
/// to `src` itself). On a case-sensitive filesystem a separate `docs/RULES.md` next to
/// `docs/rules.md` has its own exact entry, so this stays false and `mv` still refuses it.
// Used by `rgit mv`, to let case-only renames through without `-f`.
pub fn is_case_only_rename(src: &str, dest: &str) -> bool {
    if !differs_only_in_case(src, dest) || !Path::new(dest).exists() {
        return false;
    }
    let dest_path = Path::new(dest);
    let Some(dest_name) = dest_path.file_name() else { return false };
    let dir = match dest_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let Ok(entries) = fs::read_dir(dir) else { return false };
    !entries.flatten().any(|e| e.file_name() == dest_name)
}

/// Renames `src` to `dest`, which differ only in case, through a temporary name next to
/// them, so the new spelling is stored even where renaming a file onto its own other-case
/// name would be a no-op. If the second step fails, the file is put back under `src`.
// Used by `rgit mv` for case-only renames.
pub fn rename_case_only(src: &str, dest: &str) -> Result<()> {
    let tmp = format!("{}.rgit-mv-{}", src, std::process::id());
    fs::rename(src, &tmp).with_context(|| format!("failed to rename '{}' to '{}'", src, dest))?;
    if let Err(e) = fs::rename(&tmp, dest) {
        let _ = fs::rename(&tmp, src);
        return Err(e).with_context(|| format!("failed to rename '{}' to '{}'", src, dest));
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/unit/workspace/staging/engine.rs"]
mod tests;
