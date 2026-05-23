use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use colored::*;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

// ---------------------------------------------------------------------------
//  Rename / copy OptiScaler.dll
// ---------------------------------------------------------------------------

/// Rename `OptiScaler.dll` to `target_filename` (e.g. `dxgi.dll`).
///
/// Returns `Ok(())` on success or an error message.
pub fn rename_optiscaler(target_filename: &str) -> Result<(), String> {
    let src = Path::new("OptiScaler.dll");
    let dst = Path::new(target_filename);

    if !src.exists() {
        return Err("OptiScaler.dll not found".to_string());
    }

    // If the destination already exists and is different from the source,
    // remove it first (matching the original `/F` delete).
    if dst.exists() {
        if let Err(e) = fs::remove_file(dst) {
            return Err(format!(
                "Failed to remove existing {}: {}",
                target_filename, e
            ));
        }
        println!(
            "{} previous {}",
            "Removed".yellow(),
            target_filename.yellow()
        );
    }

    fs::rename(src, dst).map_err(|e| {
        format!(
            "Failed to rename OptiScaler.dll -> {}: {}\n\
             Please rename manually — no need to run setup again.",
            target_filename, e
        )
    })?;

    println!(
        "{} OptiScaler.dll -> {}",
        "Renamed".green(),
        target_filename.green()
    );
    Ok(())
}

// ---------------------------------------------------------------------------
//  Config file helpers
// ---------------------------------------------------------------------------

/// Set `Dxgi=false` inside `OptiScaler.ini` (replaces `Dxgi=auto`).
pub fn disable_dxgi_in_config() {
    let path = Path::new("OptiScaler.ini");
    if !path.exists() {
        println!("{}", "Warning: OptiScaler.ini not found (config unchanged).".yellow());
        return;
    }

    let content = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{} Could not read OptiScaler.ini: {}", "Error:".red(), e);
            return;
        }
    };

    let new_content = content.replace("Dxgi=auto", "Dxgi=false");
    if new_content == content {
        // Nothing to change; maybe already set.
        return;
    }

    if let Err(e) = fs::write(path, &new_content) {
        eprintln!("{} Could not write OptiScaler.ini: {}", "Error:".red(), e);
    } else {
        println!(
            "{} Dxgi=false in OptiScaler.ini (spoofing disabled).",
            "Set".green()
        );
    }
}

/// Enable ASI plugin loading in OptiScaler.ini (`LoadAsiPlugins=true`).
pub fn enable_asi_loading() {
    let path = Path::new("OptiScaler.ini");
    if !path.exists() {
        println!("{}", "Warning: OptiScaler.ini not found (ASI loading not enabled).".yellow());
        return;
    }

    let content = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{} Could not read OptiScaler.ini: {}", "Error:".red(), e);
            return;
        }
    };

    let new_content = content.replace("LoadAsiPlugins=auto", "LoadAsiPlugins=true");
    if new_content == content {
        return;
    }

    if let Err(e) = fs::write(path, &new_content) {
        eprintln!("{} Could not write OptiScaler.ini: {}", "Error:".red(), e);
    } else {
        println!(
            "{} LoadAsiPlugins=true in OptiScaler.ini (ASI plugins enabled).",
            "Set".green()
        );
    }
}

// ---------------------------------------------------------------------------
//  OptiPatcher download
// ---------------------------------------------------------------------------

/// Download `OptiPatcher.asi` into the `plugins/` directory.
pub fn download_optipatcher() -> bool {
    let plugins_dir = Path::new("plugins");
    if let Err(e) = fs::create_dir_all(plugins_dir) {
        eprintln!("{} Could not create plugins directory: {}", "Error:".red(), e);
        return false;
    }

    let url = "https://github.com/optiscaler/OptiPatcher/releases/download/rolling/OptiPatcher.asi";
    let dest = plugins_dir.join("OptiPatcher.asi");

    println!("{} OptiPatcher.asi ...", "Downloading".cyan());

    let mut response = match ureq::get(url).call() {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(code)) => {
            eprintln!(
                "{} Server returned {}",
                "Download failed:".red(),
                code
            );
            return false;
        }
        Err(e) => {
            eprintln!("{} Network error: {}", "Download failed:".red(), e);
            return false;
        }
    };

    let bytes = match response.body_mut().read_to_vec() {
        Ok(b) => b,
        Err(e) => {
            eprintln!("{} Failed to read response: {}", "Error:".red(), e);
            return false;
        }
    };

    if let Err(e) = fs::write(&dest, &bytes) {
        eprintln!("{} Could not write {}: {}", "Error:".red(), dest.display(), e);
        return false;
    }

    println!(
        "{} OptiPatcher.asi downloaded successfully.",
        "Done!".green()
    );
    true
}

// ---------------------------------------------------------------------------
//  Uninstaller creation
// ---------------------------------------------------------------------------

/// Generate `Remove OptiScaler.bat` — a self‑contained uninstaller script
/// that mirrors the original batch file's uninstaller exactly.
///
/// `installed_dll` is the name of the renamed OptiScaler DLL (e.g. `dxgi.dll`).
pub fn create_uninstaller(installed_dll: &str) {
    let content = format!(
        r#"@echo off
setlocal EnableDelayedExpansion
cls
echo  ::::::::  :::::::::  ::::::::::: :::::::::::  ::::::::   ::::::::      :::     :::        :::::::::: :::::::::  
echo :+:    :+: :+:    :+:     :+:         :+:     :+:    :+: :+:    :+:   :+: :+:   :+:        :+:        :+:    :+: 
echo +:+    +:+ +:+    +:+     +:+         +:+     +:+        +:+         +:+   +:+  +:+        +:+        +:+    :+: 
echo +#+    +:+ +#++:++#+      +#+         +#+     +#++:++#++ +#+        +#++:++#++: +#+        +#++:++#   +#++:++#:  
echo +#+    +#+ +#+            +#+         +#+            +#+ +#+        +#+     +#+ +#+        +#+        +#+    +#+ 
echo #+#    #+# #+#            #+#         #+#     #+#    #+# #+#    #+# #+#     #+# #+#        #+#        #+#    #+# 
echo  ########  ###            ###     ###########  ########   ########  ###     ### ########## ########## ###    ### 
echo.
echo Coping is strong with this one...
echo v2.75 - now with OptiPatcher support
echo.
echo Existing OptiScaler installation detected:
echo   - {installed_dll} (original filename: OptiScaler.dll)
echo.

set /p removeChoice="Do you want to remove OptiScaler? [y/n]: "
echo.

if "%%removeChoice%%"=="y" (
    del OptiScaler.log 2>nul
    del OptiScaler.ini 2>nul
    del OptiScaler.asi 2>nul
    del fakenvapi.dll 2>nul
    del fakenvapi.ini 2>nul
    del fakenvapi.log 2>nul
    del dlssg_to_fsr3_amd_is_better.dll 2>nul
    del dlssg_to_fsr3.log 2>nul
    if exist D3D12_Optiscaler\* del /Q D3D12_Optiscaler\* 2>nul
    rd D3D12_Optiscaler 2>nul
    if exist DlssOverrides\* del /Q DlssOverrides\* 2>nul
    rd DlssOverrides 2>nul
    if exist Licenses\* del /Q Licenses\* 2>nul
    rd Licenses 2>nul
    del "{installed_dll}" 2>nul
    echo.
    echo Deleting OptiPatcher if present
    del plugins\OptiPatcher.asi 2>nul
    rd plugins 2>nul
    echo.
    echo OptiScaler removed! Ignore the warnings about missing files.
    echo.
) else (
    echo.
    echo Operation cancelled.
    echo.
)

echo.
pause
if "%%removeChoice%%"=="y" (
    del %%0
)
"#
    );

    let path = PathBuf::from("Remove OptiScaler.bat");
    match fs::File::create(&path) {
        Ok(mut f) => {
            if let Err(e) = f.write_all(content.as_bytes()) {
                eprintln!("{} Failed to write uninstaller: {}", "Error:".red(), e);
                return;
            }
            println!("{} Remove OptiScaler.bat", "Created".green());
        }
        Err(e) => {
            eprintln!("{} Could not create uninstaller: {}", "Error:".red(), e);
        }
    }
}

// ---------------------------------------------------------------------------
//  Uninstall (native Rust, no batch file needed)
// ---------------------------------------------------------------------------

/// Remove all OptiScaler‑related files from the current directory.
///
/// Mirrors what `Remove OptiScaler.bat` does.  Silently skips missing files.
pub fn uninstall() {
    // Single files
    let files = [
        "OptiScaler.log",
        "OptiScaler.ini",
        "OptiScaler.asi",
        "fakenvapi.dll",
        "fakenvapi.ini",
        "fakenvapi.log",
        "dlssg_to_fsr3_amd_is_better.dll",
        "dlssg_to_fsr3.log",
        "Remove OptiScaler.bat",
    ];
    for name in &files {
        let p = Path::new(name);
        if p.exists() {
            if let Err(e) = fs::remove_file(p) {
                eprintln!("  Failed to delete {}: {}", name, e);
            } else {
                println!("  Deleted {}", name);
            }
        }
    }

    // Known orphan DLLs (don't bother with OriginFilename check — just try)
    let orphan_candidates = [
        "dxgi.dll",
        "winmm.dll",
        "d3d12.dll",
        "dbghelp.dll",
        "version.dll",
        "wininet.dll",
        "winhttp.dll",
    ];
    for name in &orphan_candidates {
        let p = Path::new(name);
        if p.exists() {
            if let Err(e) = fs::remove_file(p) {
                eprintln!("  Failed to delete {}: {}", name, e);
            } else {
                println!("  Deleted {}", name);
            }
        }
    }

    // Directories (remove contents then the dir itself)
    let dirs = ["D3D12_Optiscaler", "DlssOverrides", "Licenses", "plugins"];
    for name in &dirs {
        let p = Path::new(name);
        if p.exists() {
            if let Err(e) = fs::remove_dir_all(p) {
                eprintln!("  Failed to remove {}: {}", name, e);
            } else {
                println!("  Removed directory {}", name);
            }
        }
    }

    println!();
    println!(
        "{}",
        "OptiScaler removed! (warnings about missing files are safe to ignore)".green()
    );
}

// ---------------------------------------------------------------------------
//  Self‑cleanup (post‑exit batch)
// ---------------------------------------------------------------------------

/// Spawn a background script that deletes this executable after it exits,
/// mirroring the original batch's self‑deletion at the end.
pub fn schedule_self_cleanup() {
    #[cfg(windows)]
    {
        let exe_path = match std::env::current_exe() {
            Ok(p) => p,
            Err(_) => return,
        };

        let tmp = std::env::temp_dir().join("setopti_cleanup.bat");
        let content = format!(
            concat!(
                "@echo off\r\n",
                ":loop\r\n",
                "tasklist /fi \"PID eq {pid}\" 2>nul | findstr \"{pid}\" >nul 2>&1\r\n",
                "if not errorlevel 1 (\r\n",
                "  timeout /t 1 /nobreak >nul\r\n",
                "  goto loop\r\n",
                ")\r\n",
                "del \"{exe}\" >nul 2>&1\r\n",
                "del \"%~f0\" >nul 2>&1\r\n",
            ),
            pid = std::process::id(),
            exe = exe_path.display()
        );

        if let Ok(mut f) = fs::File::create(&tmp) {
            let _ = f.write_all(content.as_bytes());
            let _ = std::process::Command::new("cmd")
                .args(["/c", &tmp.to_string_lossy()])
                .creation_flags(0x08000000) // CREATE_NO_WINDOW
                .spawn();
        }
    }

    #[cfg(not(windows))]
    {
        // On Linux/macOS, we can't easily delete the running binary.
        // The user can delete it manually.
    }
}

// ===========================================================================
//  Tests
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Serialise everything that calls `set_current_dir` — it's process-wide.
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    /// Unique counter so parallel tests never clash on temp dir names.
    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    /// Run a closure inside a temporary empty directory, then clean up.
    fn with_temp_dir(f: impl FnOnce(&Path)) {
        let _guard = TEST_LOCK.lock().unwrap();
        let n = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let tmp = std::env::temp_dir().join(format!("setopti_test_{}", n));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let orig = std::env::current_dir().unwrap();
        std::env::set_current_dir(&tmp).unwrap();

        f(&tmp);

        std::env::set_current_dir(&orig).unwrap();
        let _ = std::fs::remove_dir_all(&tmp);
    }

    // ── rename_optiscaler ─────────────────────────────────────────────────

    #[test]
    fn test_rename_optiscaler_success() {
        with_temp_dir(|dir| {
            // Create a dummy OptiScaler.dll
            let src = dir.join("OptiScaler.dll");
            let mut f = std::fs::File::create(&src).unwrap();
            f.write_all(b"dll content").unwrap();
            drop(f);

            assert!(rename_optiscaler("dxgi.dll").is_ok());
            assert!(!src.exists(), "source should no longer exist");
            assert!(dir.join("dxgi.dll").exists(), "target should exist");
            assert_eq!(
                std::fs::read(dir.join("dxgi.dll")).unwrap(),
                b"dll content"
            );
        });
    }

    #[test]
    fn test_rename_optiscaler_source_missing() {
        with_temp_dir(|_| {
            let result = rename_optiscaler("dxgi.dll");
            assert!(result.is_err());
            assert!(result.unwrap_err().contains("not found"));
        });
    }

    #[test]
    fn test_rename_optiscaler_overwrite_existing() {
        with_temp_dir(|dir| {
            let src = dir.join("OptiScaler.dll");
            std::fs::write(&src, b"new").unwrap();

            // Pre-existing file with different content
            let dst = dir.join("dxgi.dll");
            std::fs::write(&dst, b"old").unwrap();

            assert!(rename_optiscaler("dxgi.dll").is_ok());
            assert_eq!(std::fs::read(&dst).unwrap(), b"new");
        });
    }

    // ── disable_dxgi_in_config ────────────────────────────────────────────

    #[test]
    fn test_disable_dxgi_replaces_auto() {
        with_temp_dir(|_| {
            std::fs::write(
                "OptiScaler.ini",
                "[OptiScaler]\nDxgi=auto\nSomeOther=value\n",
            )
            .unwrap();

            disable_dxgi_in_config();

            let content = std::fs::read_to_string("OptiScaler.ini").unwrap();
            assert!(content.contains("Dxgi=false"));
            assert!(!content.contains("Dxgi=auto"));
            assert!(content.contains("SomeOther=value"));
        });
    }

    #[test]
    fn test_disable_dxgi_no_file() {
        with_temp_dir(|_| {
            // Should not panic if file doesn't exist
            disable_dxgi_in_config();
        });
    }

    #[test]
    fn test_disable_dxgi_already_false() {
        with_temp_dir(|_| {
            std::fs::write("OptiScaler.ini", "[OptiScaler]\nDxgi=false\n").unwrap();
            disable_dxgi_in_config();
            let content = std::fs::read_to_string("OptiScaler.ini").unwrap();
            assert_eq!(content, "[OptiScaler]\nDxgi=false\n");
        });
    }

    // ── enable_asi_loading ────────────────────────────────────────────────

    #[test]
    fn test_enable_asi_replaces_auto() {
        with_temp_dir(|_| {
            std::fs::write(
                "OptiScaler.ini",
                "[OptiScaler]\nLoadAsiPlugins=auto\n",
            )
            .unwrap();

            enable_asi_loading();

            let content = std::fs::read_to_string("OptiScaler.ini").unwrap();
            assert!(content.contains("LoadAsiPlugins=true"));
            assert!(!content.contains("LoadAsiPlugins=auto"));
        });
    }

    #[test]
    fn test_enable_asi_no_file() {
        with_temp_dir(|_| {
            enable_asi_loading(); // should not panic
        });
    }

    #[test]
    fn test_enable_asi_already_true() {
        with_temp_dir(|_| {
            std::fs::write("OptiScaler.ini", "LoadAsiPlugins=true\n").unwrap();
            enable_asi_loading();
            let content = std::fs::read_to_string("OptiScaler.ini").unwrap();
            assert_eq!(content, "LoadAsiPlugins=true\n");
        });
    }

    // ── uninstall ─────────────────────────────────────────────────────────

    #[test]
    fn test_uninstall_clean_dir() {
        with_temp_dir(|_| {
            // Should not panic in an empty directory
            uninstall();
        });
    }

    #[test]
    fn test_uninstall_removes_files() {
        with_temp_dir(|dir| {
            for name in &[
                "OptiScaler.log",
                "OptiScaler.ini",
                "fakenvapi.dll",
                "dlssg_to_fsr3_amd_is_better.dll",
            ] {
                std::fs::write(dir.join(name), b"x").unwrap();
            }
            std::fs::create_dir_all(dir.join("plugins")).unwrap();
            std::fs::write(dir.join("plugins").join("OptiPatcher.asi"), b"x").unwrap();

            uninstall();

            for name in &[
                "OptiScaler.log",
                "OptiScaler.ini",
                "fakenvapi.dll",
                "dlssg_to_fsr3_amd_is_better.dll",
            ] {
                assert!(!dir.join(name).exists(), "{} should have been deleted", name);
            }
            assert!(!dir.join("plugins").exists(), "plugins dir should have been removed");
        });
    }

    // ── create_uninstaller ────────────────────────────────────────────────

    #[test]
    fn test_create_uninstaller_writes_file() {
        with_temp_dir(|_| {
            create_uninstaller("dxgi.dll");
            assert!(Path::new("Remove OptiScaler.bat").exists());
            let content = std::fs::read_to_string("Remove OptiScaler.bat").unwrap();
            assert!(content.contains("dxgi.dll"));
            assert!(content.contains("OptiScaler"));
        });
    }
}
