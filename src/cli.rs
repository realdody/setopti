use std::path::PathBuf;

use clap::Parser;

/// OptiScaler Setup Utility
///
/// Interactive installer that renames OptiScaler.dll to a game‑compatible
/// filename, configures DLSS spoofing, and optionally downloads the
/// OptiPatcher plugin.
///
/// When invoked without flags the tool runs fully interactively.
/// Provide flags (especially `--filename`) to run headless / scripted.
#[derive(Parser, Debug)]
#[command(name = "setopti", version, about)]
pub struct Cli {
    // ── Target / location ───────────────────────────────────────────────
    /// Game directory to install into (default: current directory)
    #[arg(long, value_name = "DIR")]
    pub game_dir: Option<PathBuf>,

    /// Target rename — one of: dxgi.dll, winmm.dll, version.dll,
    /// dbghelp.dll, d3d12.dll, wininet.dll, winhttp.dll, OptiScaler.asi
    #[arg(long, value_name = "NAME")]
    pub filename: Option<String>,

    // ── GPU / spoofing ───────────────────────────────────────────────────
    /// GPU vendor override — "nvidia" or "amd"/"intel"
    #[arg(long, value_name = "TYPE")]
    pub gpu: Option<String>,

    /// Enable DLSS spoofing — "on"/"true" or "off"/"false"
    #[arg(long, value_name = "BOOL")]
    pub spoofing: Option<String>,

    // ── OptiPatcher ──────────────────────────────────────────────────────
    /// Download and install OptiPatcher (forces yes)
    #[arg(long, conflicts_with = "no_optipatcher")]
    pub optipatcher: bool,

    /// Skip OptiPatcher download (forces no)
    #[arg(long)]
    pub no_optipatcher: bool,

    // ── File management ──────────────────────────────────────────────────
    /// Auto‑delete old / conflicting OptiScaler files
    #[arg(long)]
    pub delete_old: bool,

    /// Uninstall OptiScaler (remove all related files)
    #[arg(long)]
    pub uninstall: bool,

    // ── Behaviour ────────────────────────────────────────────────────────
    /// Auto‑confirm every prompt (fully non‑interactive when combined
    /// with other flags)
    #[arg(short = 'y', long)]
    pub yes: bool,

    /// Preview what would be done without actually making changes
    #[arg(long)]
    pub dry_run: bool,
}
