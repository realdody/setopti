use std::path::{Path, PathBuf};
use std::process::Command;

/// Represents an old / conflicting OptiScaler file found in the directory.
#[derive(Debug)]
pub struct OldFile {
    pub path: PathBuf,
    pub kind: OldFileKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OldFileKind {
    /// nvapi64.dll, nvngx.dll, OptiScaler.asi, or Remove OptiScaler.bat
    KnownConflict,
    /// A DLL whose OriginalFilename is "OptiScaler.dll"
    OrphanDll,
}

/// GPU vendor detected on the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuType {
    AmdOrIntel,
    Nvidia,
}

// ---------------------------------------------------------------------------
//  Old / conflicting file detection
// ---------------------------------------------------------------------------

/// Returns a list of old / conflicting files in `dir` (defaults to `.`).
///
/// Checks:
/// 1. Hard-coded names that are known to conflict:  nvapi64.dll, nvngx.dll,
///    OptiScaler.asi, Remove OptiScaler.bat.
/// 2. DLLs whose *OriginalFilename* (version-info) is "OptiScaler.dll":
///    dxgi.dll, winmm.dll, d3d12.dll, dbghelp.dll, version.dll,
///    wininet.dll, winhttp.dll.
pub fn find_old_files(dir: &Path) -> Vec<OldFile> {
    let mut results = Vec::new();

    // -- known conflict names -------------------------------------------
    let known = [
        "nvapi64.dll",
        "nvngx.dll",
        "OptiScaler.asi",
        "Remove OptiScaler.bat",
    ];
    for name in &known {
        let p = dir.join(name);
        if p.exists() {
            results.push(OldFile {
                path: p,
                kind: OldFileKind::KnownConflict,
            });
        }
    }

    // -- DLLs whose version‑info marks them as OptiScaler.dll -----------
    let dll_candidates = [
        "dxgi.dll",
        "winmm.dll",
        "d3d12.dll",
        "dbghelp.dll",
        "version.dll",
        "wininet.dll",
        "winhttp.dll",
    ];
    for name in &dll_candidates {
        let p = dir.join(name);
        if p.exists() && is_optiscaler_dll(&p) {
            results.push(OldFile {
                path: p,
                kind: OldFileKind::OrphanDll,
            });
        }
    }

    results
}

/// Returns `true` if the file's *OriginalFilename* (version resource)
/// is "OptiScaler.dll".
fn is_optiscaler_dll(path: &Path) -> bool {
    get_original_filename(path).is_some_and(|n| {
        n.eq_ignore_ascii_case("OptiScaler.dll")
    })
}

/// Read the `OriginalFilename` from a PE file's version resources.
///
/// On Windows we use PowerShell (matching the original batch behaviour);
/// on other platforms we always return `None`.
fn get_original_filename(path: &Path) -> Option<String> {
    #[cfg(windows)]
    {
        let disp = path.display().to_string();
        // Wrap in single quotes so paths with spaces are safe.
        let script = format!(
            "(Get-Item '{}').VersionInfo.OriginalFilename",
            disp.replace('\'', "''")
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let s = String::from_utf8(out.stdout).ok()?;
        let trimmed = s.trim();
        if trimmed.is_empty() { None } else { Some(trimmed.to_owned()) }
    }

    #[cfg(not(windows))]
    {
        let _ = path; // unused
        None
    }
}

// ---------------------------------------------------------------------------
//  Unreal Engine folder detection
// ---------------------------------------------------------------------------

/// Returns `true` if `dir` contains an `Engine` subdirectory.
pub fn detect_unreal_engine(dir: &Path) -> bool {
    dir.join("Engine").is_dir()
}

// ---------------------------------------------------------------------------
//  Wine detection
// ---------------------------------------------------------------------------

/// Returns `true` if we are running under Wine (Windows registry key
/// `HKCU\Software\Wine` is present).
pub fn detect_wine() -> bool {
    #[cfg(windows)]
    {
        let out = Command::new("reg")
            .args(["query", r"HKEY_CURRENT_USER\Software\Wine"])
            .output();
        matches!(out, Ok(o) if o.status.success())
    }

    #[cfg(not(windows))]
    {
        // Wine detection only makes sense when running a Windows binary
        // under Wine.  On native Linux/macOS we don't care.
        false
    }
}

// ---------------------------------------------------------------------------
//  Nvidia driver detection
// ---------------------------------------------------------------------------

/// Returns `true` if a system‑wide `nvapi64.dll` is found (indicating
/// an Nvidia driver is installed).
pub fn detect_nvidia_driver() -> bool {
    #[cfg(windows)]
    {
        let system32 = std::env::var("windir")
            .map(|w| PathBuf::from(w).join("system32"))
            .unwrap_or_else(|_| PathBuf::from(r"C:\Windows\system32"));
        system32.join("nvapi64.dll").exists()
    }

    #[cfg(not(windows))]
    {
        false
    }
}

// ---------------------------------------------------------------------------
//  Connectivity test (GitHub reachability)
// ---------------------------------------------------------------------------

/// Returns `true` if `github.com` is reachable (simple ping).
pub fn check_connectivity() -> bool {
    #[cfg(windows)]
    {
        let out = Command::new("ping")
            .args(["-n", "1", "-w", "3000", "github.com"])
            .output();
        matches!(out, Ok(o) if o.status.success())
    }

    #[cfg(not(windows))]
    {
        let out = Command::new("ping")
            .args(["-c", "1", "-W", "3", "github.com"])
            .output();
        matches!(out, Ok(o) if o.status.success())
    }
}

// ---------------------------------------------------------------------------
//  OptiPatcher game‑support detection
// ---------------------------------------------------------------------------

/// Check whether any `.exe` in the current directory is listed in OptiPatcher's
/// `dllmain.cpp` (via `CHECK_UE` / `exeName` patterns).
pub fn check_optipatcher_support(dir: &Path) -> bool {
    let url = "https://raw.githubusercontent.com/optiscaler/OptiPatcher/main/OptiPatcher/dllmain.cpp";

    let mut response = match ureq::get(url).call() {
        Ok(r) => r,
        Err(_) => return false,
    };
    let code = match response.body_mut().read_to_string() {
        Ok(s) => s,
        Err(_) => return false,
    };

    // Collect supported EXE names from CHECK_UE(base) and exeName == "…"
    let mut supported: Vec<String> = Vec::new();

    // Pattern 1: CHECK_UE(SomeName)  →  "SomeName-win64-shipping.exe" and "SomeName-wingdk-shipping.exe"
    for cap in code
        .match_indices("CHECK_UE")
        .filter_map(|(start, _)| {
            let rest = &code[start + 9..];
            if let Some(paren) = rest.strip_prefix('(') {
                let end = paren.find(')')?;
                let base = paren[..end].trim().to_string();
                Some(base)
            } else {
                None
            }
        })
    {
        supported.push(format!("{}-win64-shipping.exe", cap.to_lowercase()));
        supported.push(format!("{}-wingdk-shipping.exe", cap.to_lowercase()));
    }

    // Pattern 2: exeName == "literal"  (single or double quotes)
    for cap in code
        .match_indices("exeName")
        .filter_map(|(start, _)| {
            let after = &code[start + 7..];
            // skip whitespace, skip ==, skip whitespace, then expect quote
            let after_eq = after.trim_start();
            if let Some(eq) = after_eq.strip_prefix("==") {
                let after_op = eq.trim_start();
                if after_op.starts_with('"') || after_op.starts_with('\'') {
                    let quote = after_op.chars().next().unwrap();
                    let inside = &after_op[1..];
                    if let Some(end) = inside.find(quote) {
                        return Some(inside[..end].to_string());
                    }
                }
            }
            None
        })
    {
        supported.push(cap.to_lowercase());
    }

    // Check local .exe files against the supported list
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return false,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().map(|e| e.eq_ignore_ascii_case("exe")) == Some(true) {
            if let Some(name) = path.file_name() {
                let name_lower = name.to_string_lossy().to_lowercase();
                if supported.contains(&name_lower) {
                    return true;
                }
            }
        }
    }

    false
}

// ---------------------------------------------------------------------------
//  Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // ── Unreal Engine detection ───────────────────────────────────────────

    #[test]
    fn test_detect_unreal_engine_no_folder() {
        let tmp = std::env::temp_dir().join("setopti_test_no_engine");
        let _ = std::fs::create_dir_all(&tmp);
        assert!(!detect_unreal_engine(&tmp));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_detect_unreal_engine_with_folder() {
        let tmp = std::env::temp_dir().join("setopti_test_with_engine");
        let _ = std::fs::create_dir_all(tmp.join("Engine"));
        assert!(detect_unreal_engine(&tmp));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    // ── GpuType ───────────────────────────────────────────────────────────

    #[test]
    fn test_gpu_type_is_copy() {
        let a = GpuType::AmdOrIntel;
        let _b = a;
        assert!(matches!(a, GpuType::AmdOrIntel));
    }

    // ── find_old_files ────────────────────────────────────────────────────

    #[test]
    fn test_find_old_files_empty_dir() {
        let tmp = std::env::temp_dir().join("setopti_test_old_empty");
        let _ = std::fs::create_dir_all(&tmp);
        let found = find_old_files(&tmp);
        assert!(found.is_empty(), "expected no old files in empty dir, got {:?}", found);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_find_old_files_known_conflicts() {
        let tmp = std::env::temp_dir().join("setopti_test_old_known");
        let _ = std::fs::create_dir_all(&tmp);

        // Touch known conflict files
        for name in &["nvapi64.dll", "nvngx.dll", "OptiScaler.asi", "Remove OptiScaler.bat"] {
            let _ = std::fs::File::create(tmp.join(name));
        }

        let found = find_old_files(&tmp);
        // At least the 4 known files should be found (orphan DLL detection
        // depends on PowerShell / real version info, so it may not fire here)
        assert!(found.len() >= 4, "expected ≥4 old files, got {}: {:?}", found.len(), found);

        for f in &found {
            assert!(matches!(f.kind, OldFileKind::KnownConflict));
        }

        let _ = std::fs::remove_dir_all(&tmp);
    }

    // ── Wine detection (always returns false outside Windows) ─────────────

    #[test]
    fn test_detect_wine_not_wine() {
        // Outside a Wine environment this should always be false.
        // On Windows it will be false unless the test happens to run under Wine.
        assert!(!detect_wine());
    }

    // ── Nvidia driver detection ───────────────────────────────────────────

    #[test]
    fn test_detect_nvidia_driver_is_bool() {
        // Just verify it returns without panicking
        let _ = detect_nvidia_driver();
    }

    // ── Connectivity ──────────────────────────────────────────────────────

    #[test]
    fn test_connectivity_is_bool() {
        // Just verify it returns without panicking
        let _ = check_connectivity();
    }
}
