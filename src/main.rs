mod actions;
mod checks;
mod cli;

use std::io::{self, Write};
use std::path::Path;

use checks::{GpuType, OldFileKind};
use colored::*;
use clap::Parser;

// ===========================================================================
//  Banners
// ===========================================================================

const BANNER: &str = r"
 ::::::::  :::::::::  ::::::::::: :::::::::::  ::::::::   ::::::::      :::     :::        :::::::::: :::::::::  
:+:    :+: :+:    :+:     :+:         :+:     :+:    :+: :+:    :+:   :+: :+:   :+:        :+:        :+:    :+: 
+:+    +:+ +:+    +:+     +:+         +:+     +:+        +:+         +:+   +:+  +:+        +:+        +:+    :+: 
+#+    +:+ +#++:++#+      +#+         +#+     +#++:++#++ +#+        +#++:++#++: +#+        +#++:++#   +#++:++#:  
+#+    +#+ +#+            +#+         +#+            +#+ +#+        +#+     +#+ +#+        +#+        +#+    +#+ 
#+#    #+# #+#            #+#         #+#     #+#    #+# #+#    #+# #+#     #+# #+#        #+#        #+#    #+# 
 ########  ###            ###     ###########  ########   ########  ###     ### ########## ########## ###    ### 
";

const SUCCESS_ART: &str = r"
   ___                 
  (_         '        
  /__  /)   /  () (/  
          _/      /    
";

fn print_banner() {
    println!("{}", BANNER.yellow().bold());
    println!("{}", "Coping is strong with this one...".cyan().italic());
    println!("{}", "v2.75 — now with OptiPatcher support".green());
    println!();
}

fn print_success() {
    println!("{}", SUCCESS_ART.green());
}

// ===========================================================================
//  I/O Helpers  (with CLI‑override support)
// ===========================================================================

/// Interactive yes/no — returns `auto` when Some, otherwise prompts.
fn prompt_yes_no(prompt: &str, auto: Option<bool>) -> bool {
    if let Some(val) = auto {
        return val;
    }
    loop {
        print!("{} [y/n]: ", prompt);
        io::stdout().flush().ok();
        let mut input = String::new();
        io::stdin().read_line(&mut input).ok();
        match input.trim().to_lowercase().as_str() {
            "y" | "yes" => return true,
            "n" | "no" => return false,
            "" => return true, // default: yes
            _ => println!("Please enter 'y' or 'n'."),
        }
    }
}

/// Interactive numbered choice — returns `auto` when Some, otherwise prompts.
fn prompt_choice(prompt: &str, max: usize, default: Option<usize>, auto: Option<usize>) -> Option<usize> {
    if let Some(val) = auto {
        return Some(val);
    }
    loop {
        print!("{}", prompt);
        io::stdout().flush().ok();
        let mut input = String::new();
        io::stdin().read_line(&mut input).ok();
        let trimmed = input.trim();

        if trimmed.is_empty() {
            if let Some(d) = default {
                return Some(d);
            }
        }

        match trimmed.parse::<usize>() {
            Ok(n) if n >= 1 && n <= max => return Some(n - 1),
            _ => println!("Invalid choice. Enter a number between 1 and {}.", max),
        }
    }
}

/// Wait for Enter — skipped when running non‑interactively.
fn wait_for_enter(skip: bool) {
    if skip {
        return;
    }
    println!();
    print!("{}", "Press Enter to exit...".dimmed());
    io::stdout().flush().ok();
    let mut _input = String::new();
    io::stdin().read_line(&mut _input).ok();
}

// ===========================================================================
//  Shared filename list
// ===========================================================================

const FILENAME_OPTIONS: &[&str] = &[
    "dxgi.dll",
    "winmm.dll",
    "version.dll",
    "dbghelp.dll",
    "d3d12.dll",
    "wininet.dll",
    "winhttp.dll",
    "OptiScaler.asi",
];

const FILENAME_LABELS: &[&str] = &[
    "dxgi.dll (default, most compatible)",
    "winmm.dll (Vulkan preferred)",
    "version.dll (XGP / MS Store)",
    "dbghelp.dll",
    "d3d12.dll",
    "wininet.dll",
    "winhttp.dll",
    "OptiScaler.asi (ASI loader)",
];

/// Resolve a `--filename` string into an index into `FILENAME_OPTIONS`,
/// or `None` if it's a custom name.
fn resolve_filename_arg(name: &str) -> Option<&'static str> {
    FILENAME_OPTIONS
        .iter()
        .find(|opt| opt.eq_ignore_ascii_case(name))
        .copied()
}

// ===========================================================================
//  CLI‑override parsers
// ===========================================================================

fn parse_gpu_arg(val: Option<&str>) -> Option<GpuType> {
    match val {
        Some(s) => match s.to_ascii_lowercase().as_str() {
            "nvidia" | "nv" => Some(GpuType::Nvidia),
            "amd" | "intel" | "amd/intel" => Some(GpuType::AmdOrIntel),
            other => {
                eprintln!(
                    "{} Unknown GPU type '{}', expected 'nvidia' or 'amd'. Falling back to interactive.",
                    "Warning:".yellow(),
                    other
                );
                None
            }
        },
        None => None,
    }
}

fn parse_bool_arg(val: Option<&str>) -> Option<bool> {
    match val {
        Some("on") | Some("true") | Some("yes") | Some("1") => Some(true),
        Some("off") | Some("false") | Some("no") | Some("0") => Some(false),
        Some(other) => {
            eprintln!(
                "{} Unknown value '{}' for boolean flag, expected on/off/true/false. Falling back to interactive.",
                "Warning:".yellow(),
                other
            );
            None
        }
        None => None,
    }
}

// ===========================================================================
//  Main orchestration
// ===========================================================================

fn run(cli: &cli::Cli) -> bool {
    // ── Extract CLI overrides ──────────────────────────────────────────
    let auto_yes = cli.yes;
    let auto_filename: Option<&str> = cli.filename.as_deref();
    let auto_gpu = parse_gpu_arg(cli.gpu.as_deref());
    let auto_spoofing = parse_bool_arg(cli.spoofing.as_deref());
    let auto_optipatcher: Option<bool> = if cli.optipatcher {
        Some(true)
    } else if cli.no_optipatcher {
        Some(false)
    } else {
        None
    };
    let auto_delete_old: Option<bool> = if cli.delete_old { Some(true) } else { None };
    let dry_run = cli.dry_run;

    // ------------------------------------------------------------------
    // 0. Banner (only in interactive mode or first run)
    // ------------------------------------------------------------------
    print_banner();

    // ------------------------------------------------------------------
    // 1. Check OptiScaler.dll exists
    // ------------------------------------------------------------------
    if !Path::new("OptiScaler.dll").exists() {
        println!("{}", "OptiScaler.dll file not found!".red().bold());
        println!();
        println!("Either a folder permissions issue or the repo source code was downloaded.");
        println!();
        println!("If \"OptiScaler.dll\" exists elsewhere, please manually rename it to a");
        println!("supported filename (e.g. dxgi.dll / winmm.dll) and you are done!");
        println!("No need to run the setup again after renaming.");
        println!();
        println!("If .sln or .git files are in the folder, you have the source code.");
        println!("Please download OptiScaler properly from the Releases page on GitHub.");
        println!();
        return false;
    }

    // ------------------------------------------------------------------
    // 2. Old / conflicting files
    // ------------------------------------------------------------------
    let old_files = checks::find_old_files(Path::new("."));
    if !old_files.is_empty() {
        println!(
            "{} Possible old OptiScaler files detected!",
            "WARNING:".yellow().bold()
        );
        for f in &old_files {
            let label = match f.kind {
                OldFileKind::KnownConflict => "",
                OldFileKind::OrphanDll => " (original filename: OptiScaler.dll)",
            };
            println!("  - {}{}", f.path.display(), label);
        }
        println!();
        println!("These files may conflict with the current version of OptiScaler.");
        println!("It is recommended to delete them.");
        println!();

        if prompt_yes_no("Do you want to delete these files?", auto_delete_old) {
            for f in &old_files {
                if let Err(e) = std::fs::remove_file(&f.path) {
                    eprintln!("  Failed to delete {}: {}", f.path.display(), e);
                } else {
                    println!("  Deleted {}", f.path.display());
                }
            }
            println!("{}", "Done!".green());
        } else {
            println!("Skipping deletion. Note that these files may cause issues.");
        }
        println!();
    }

    // ------------------------------------------------------------------
    // 3. Unreal Engine folder check
    // ------------------------------------------------------------------
    if checks::detect_unreal_engine(Path::new(".")) {
        println!(
            "{}",
            "Found Engine folder — if this is an Unreal Engine game, please extract"
                .yellow()
        );
        println!(
            "{}",
            "OptiScaler to #CODENAME#\\Binaries\\Win64 instead.".yellow()
        );
        println!();

        if !prompt_yes_no("Continue installation to the current folder?", if auto_yes { Some(true) } else { None }) {
            return false;
        }
        println!();
    }

    // ------------------------------------------------------------------
    // 4. Filename selection
    // ------------------------------------------------------------------
    let selected = match auto_filename {
        Some(name) => {
            // Accept the CLI-provided name; optionally warn if not a known one.
            if resolve_filename_arg(name).is_none() {
                println!(
                    "{} '{}' is not one of the standard filenames. Proceeding anyway.",
                    "Note:".cyan(),
                    name
                );
            }
            // Overwrite check: in interactive mode, if the file already exists
            // we still ask (unless --yes is active).
            if Path::new(name).exists() && !auto_yes {
                println!();
                println!(
                    "{} {} already exists.",
                    "WARNING:".yellow().bold(),
                    name
                );
                println!();
                if !prompt_yes_no(&format!("Overwrite {}?", name), None) {
                    println!("Aborted by user.");
                    return false;
                }
            }
            name.to_owned()
        }
        None => {
            // Interactive filename menu
            let name = loop {
                println!("Choose a filename for OptiScaler (dxgi.dll is the most compatible):");
                println!("(For Vulkan: winmm.dll. For XGP/MS Store: winmm/version.dll may be better)");
                println!();
                for (i, label) in FILENAME_LABELS.iter().enumerate() {
                    println!("  [{}] {}", i + 1, label);
                }
                println!();

                let choice = prompt_choice("Enter 1-8 (or press Enter for default): ", 8, Some(1), None);
                let idx = choice.unwrap_or(0);
                let name = FILENAME_OPTIONS[idx];

                if Path::new(name).exists() {
                    println!();
                    println!(
                        "{} {} already exists in the current folder.",
                        "WARNING:".yellow().bold(),
                        name
                    );
                    println!();
                    if prompt_yes_no(&format!("Do you want to overwrite {}?", name), None) {
                        break name;
                    }
                    println!();
                    continue;
                }
                break name;
            };
            name.to_owned()
        }
    };
    println!();

    // ------------------------------------------------------------------
    // 5. Wine detection
    // ------------------------------------------------------------------
    let is_wine = checks::detect_wine();
    if is_wine {
        println!("{}", "Using Wine — skipping spoofing checks.".cyan());
        println!(
            "{}",
            "If needed, you can disable spoofing by setting Dxgi=false in the config.".dimmed()
        );
        println!();
        if !auto_yes {
            print!("{}", "Press Enter to continue...".dimmed());
            io::stdout().flush().ok();
            let mut _input = String::new();
            io::stdin().read_line(&mut _input).ok();
        }
        println!();
        perform_rename(&selected, dry_run);
        return true;
    }

    // ------------------------------------------------------------------
    // 6. GPU detection / selection
    // ------------------------------------------------------------------
    let gpu_type = if let Some(gpu) = auto_gpu {
        gpu
    } else {
        let nvidia_detected = checks::detect_nvidia_driver();
        if nvidia_detected {
            println!("{}", "Nvidia driver files detected.".cyan());
        }
        println!();
        println!("Are you using an Nvidia GPU or AMD/Intel GPU?");
        println!("  [1] AMD/Intel");
        println!("  [2] Nvidia");
        println!();

        let hint = if nvidia_detected {
            "Enter 1 or 2 (Detected Nvidia): "
        } else {
            "Enter 1 or 2 (Detected AMD/Intel): "
        };
        let default_gpu = if nvidia_detected { Some(2) } else { None };
        let choice = prompt_choice(hint, 2, default_gpu, None);
        match choice {
            Some(0) => GpuType::AmdOrIntel,
            Some(1) => GpuType::Nvidia,
            _ => unreachable!(),
        }
    };
    println!();

    // Nvidia skips spoofing / OptiPatcher
    if gpu_type == GpuType::Nvidia {
        perform_rename(&selected, dry_run);
        return true;
    }

    // ------------------------------------------------------------------
    // 7. DLSS spoofing (AMD/Intel only)
    // ------------------------------------------------------------------
    let enable_spoofing = prompt_yes_no(
        "Will you try to use DLSS inputs to replace with FSR/XeSS?\n\
         (enables Nvidia spoofing, required for DLSS-FG, Reflex -> AL2)\n\
         \n\
         If you want to change the setting later, edit OptiScaler.ini\n\
         and set Dxgi=false to disable spoofing and reverse.\n\
         \n\
         Enable DLSS spoofing? [Y/n]",
        auto_spoofing,
    );
    println!();

    if !enable_spoofing && !dry_run {
        actions::disable_dxgi_in_config();
        println!();
    }

    // ------------------------------------------------------------------
    // 8. OptiPatcher check (AMD/Intel only)
    // ------------------------------------------------------------------
    handle_optipatcher(auto_optipatcher, auto_yes, dry_run);

    // ------------------------------------------------------------------
    // 9. Rename & finish
    // ------------------------------------------------------------------
    perform_rename(&selected, dry_run);
    true
}

// ---------------------------------------------------------------------------
//  Helpers
// ---------------------------------------------------------------------------

/// Handle the OptiPatcher flow: check existence, optionall re‑download,
/// or skip entirely based on CLI overrides.
fn handle_optipatcher(auto: Option<bool>, auto_yes: bool, dry_run: bool) {
    // --optipatcher → force download (skip existing check)
    if auto == Some(true) {
        if !dry_run {
            download_optipatcher_if_supported(auto_yes);
        } else {
            println!("{}", "[dry‑run] Would download OptiPatcher.asi".dimmed());
        }
        return;
    }

    // --no-optipatcher → skip everything
    if auto == Some(false) {
        println!("Skipping OptiPatcher (--no-optipatcher).");
        return;
    }

    // Interactive: check for existing install
    let existing = find_existing_optipatcher();
    if let Some(ref ex) = existing {
        println!("OptiPatcher found: {}", ex.display());
        println!("If the existing version works properly, it might be best to keep it.");
        println!();

        if prompt_yes_no("Do you want to re-download a possibly newer version?", None) {
            if dry_run {
                println!("{} Would delete {} and download new version.", "[dry‑run]".dimmed(), ex.display());
            } else {
                println!("Deleting {} ...", ex.display());
                let _ = std::fs::remove_file(ex);
                download_optipatcher_if_supported(auto_yes);
            }
        } else {
            println!("Keeping existing OptiPatcher — skipping download.");
        }
    } else {
        if !dry_run {
            download_optipatcher_if_supported(auto_yes);
        } else {
            println!("{} Would check and potentially download OptiPatcher.asi", "[dry‑run]".dimmed());
        }
    }
}

/// Look for any file matching `plugins\*OptiPatcher*.asi`.
fn find_existing_optipatcher() -> Option<std::path::PathBuf> {
    let plugins = Path::new("plugins");
    if !plugins.is_dir() {
        return None;
    }
    for entry in std::fs::read_dir(plugins).ok()? {
        let entry = entry.ok()?;
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name.contains("optipatcher") && name.ends_with(".asi") {
            return Some(entry.path());
        }
    }
    None
}

/// Check connectivity → check game support → optionally download.
fn download_optipatcher_if_supported(auto_yes: bool) {
    println!();
    println!("Checking for OptiPatcher compatibility...");
    println!("Press Ctrl+C if this gets stuck to skip to setup completion.");

    if !checks::check_connectivity() {
        println!("Offline or GitHub blocked. Skipping OptiPatcher check.");
        return;
    }

    if !checks::check_optipatcher_support(Path::new(".")) {
        println!("No OptiPatcher support detected for this game.");
        return;
    }

    println!();
    println!("{}", "OptiPatcher support detected!".green().bold());
    println!("An Opti plugin used for unlocking DLSS/DLSS-FG inputs, avoiding");
    println!("spoofing and performance overhead in supported games.");
    println!("More info available on the OptiPatcher GitHub page.");
    println!();

    if prompt_yes_no("Download OptiPatcher.asi?", Some(auto_yes)) {
        if actions::download_optipatcher() {
            actions::enable_asi_loading();
        }
        println!();
    }
}

/// Copy/rename OptiScaler.dll to the selected filename, create the uninstaller.
fn perform_rename(selected: &str, dry_run: bool) {
    if dry_run {
        println!(
            "{} Would rename OptiScaler.dll -> {}",
            "[dry‑run]".dimmed(),
            selected.yellow()
        );
        println!(
            "{} Would create Remove OptiScaler.bat",
            "[dry‑run]".dimmed()
        );
        println!();
        println!("{}", "Dry‑run completed — no changes made.".green().bold());
        return;
    }

    if let Err(e) = actions::rename_optiscaler(selected) {
        eprintln!("{}", e.red());
        println!();
        println!(
            "Please rename OptiScaler.dll manually to {}.",
            selected.yellow()
        );
        println!("No need to run setup again after that.");
        return;
    }
    println!();

    actions::create_uninstaller(selected);

    println!();
    print_success();
    println!("{}", "OptiScaler setup completed successfully!".green().bold());
}

// ===========================================================================
//  Entry point
// ===========================================================================

fn main() {
    // Enable ANSI/VT100 escape sequences on Windows 10+
    #[cfg(windows)]
    let _ = colored::control::set_virtual_terminal(true);

    let cli = cli::Cli::parse();
    let auto_yes = cli.yes;

    // ── Handle --uninstall mode ──────────────────────────────────────────
    if cli.uninstall {
        print_banner();
        if auto_yes || prompt_yes_no("Remove all OptiScaler files?", None) {
            if cli.dry_run {
                println!("{} Would uninstall all OptiScaler files.", "[dry‑run]".dimmed());
            } else {
                actions::uninstall();
            }
        }
        wait_for_enter(auto_yes);
        return;
    }

    // ── Handle --game-dir ────────────────────────────────────────────────
    if let Some(dir) = &cli.game_dir {
        if let Err(e) = std::env::set_current_dir(dir) {
            eprintln!(
                "{} Could not change to directory '{}': {}",
                "Error:".red(),
                dir.display(),
                e
            );
            std::process::exit(1);
        }
        println!("{} {}", "Working directory:".cyan(), dir.display());
        println!();
    }

    // ── Run setup ────────────────────────────────────────────────────────
    let success = run(&cli);

    wait_for_enter(auto_yes);

    if success && !cli.dry_run {
        actions::schedule_self_cleanup();
    }
}

// ===========================================================================
//  Tests
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;

    // ── resolve_filename_arg ──────────────────────────────────────────────

    #[test]
    fn test_resolve_known_names() {
        for &name in FILENAME_OPTIONS {
            assert_eq!(resolve_filename_arg(name), Some(name), "should match {}", name);
        }
    }

    #[test]
    fn test_resolve_case_insensitive() {
        assert_eq!(resolve_filename_arg("DXGI.DLL"), Some("dxgi.dll"));
        assert_eq!(resolve_filename_arg("WINMM.dll"), Some("winmm.dll"));
    }

    #[test]
    fn test_resolve_custom_name() {
        assert_eq!(resolve_filename_arg("custom.dll"), None);
        assert_eq!(resolve_filename_arg(""), None);
    }

    // ── parse_gpu_arg ─────────────────────────────────────────────────────

    #[test]
    fn test_parse_gpu_nvidia() {
        assert_eq!(parse_gpu_arg(Some("nvidia")), Some(GpuType::Nvidia));
        assert_eq!(parse_gpu_arg(Some("nv")), Some(GpuType::Nvidia));
        assert_eq!(parse_gpu_arg(Some("NVIDIA")), Some(GpuType::Nvidia));
    }

    #[test]
    fn test_parse_gpu_amd() {
        assert_eq!(parse_gpu_arg(Some("amd")), Some(GpuType::AmdOrIntel));
        assert_eq!(parse_gpu_arg(Some("intel")), Some(GpuType::AmdOrIntel));
        assert_eq!(parse_gpu_arg(Some("AMD")), Some(GpuType::AmdOrIntel));
    }

    #[test]
    fn test_parse_gpu_unknown() {
        assert_eq!(parse_gpu_arg(Some("ati")), None);
        assert_eq!(parse_gpu_arg(Some("")), None);
        assert_eq!(parse_gpu_arg(None), None);
    }

    // ── parse_bool_arg ────────────────────────────────────────────────────

    #[test]
    fn test_parse_bool_true() {
        assert_eq!(parse_bool_arg(Some("on")), Some(true));
        assert_eq!(parse_bool_arg(Some("true")), Some(true));
        assert_eq!(parse_bool_arg(Some("yes")), Some(true));
        assert_eq!(parse_bool_arg(Some("1")), Some(true));
    }

    #[test]
    fn test_parse_bool_false() {
        assert_eq!(parse_bool_arg(Some("off")), Some(false));
        assert_eq!(parse_bool_arg(Some("false")), Some(false));
        assert_eq!(parse_bool_arg(Some("no")), Some(false));
        assert_eq!(parse_bool_arg(Some("0")), Some(false));
    }

    #[test]
    fn test_parse_bool_unknown() {
        assert_eq!(parse_bool_arg(Some("maybe")), None);
        assert_eq!(parse_bool_arg(Some("")), None);
        assert_eq!(parse_bool_arg(None), None);
    }

    // ─── FILENAME_OPTIONS / LABELS consistency ─────────────────────────────

    #[test]
    fn test_filename_lists_match_length() {
        assert_eq!(FILENAME_OPTIONS.len(), FILENAME_LABELS.len());
    }
}
