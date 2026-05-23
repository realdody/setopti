# SetOpti

**OptiScaler Setup Utility** — cross-platform CLI replacement for the legacy `setup.bat`.

[![CI](https://github.com/realdody/setopti/actions/workflows/ci.yml/badge.svg)](https://github.com/realdody/setopti/actions/workflows/ci.yml)

SetOpti renames `OptiScaler.dll` to a game‑compatible name, configures DLSS
spoofing in `OptiScaler.ini`, and can optionally download the
[OptiPatcher](https://github.com/optiscaler/OptiPatcher) ASI plugin —
all from one binary with no PowerShell or batch file dependencies.

---

## Quick start

```bash
# Interactive (same workflow as the original setup.bat)
setopti

# Fully automated — no prompts
setopti --game-dir "D:\Games\MyGame" --filename dxgi.dll --gpu amd --yes

# Preview everything without touching files
setopti --game-dir "D:\Games\MyGame" --filename winmm.dll --dry-run
```

## CLI reference

| Flag | Description |
|------|-------------|
| `--game-dir <DIR>` | Target game directory (default: `.`) |
| `--filename <NAME>` | Rename target — `dxgi.dll`, `winmm.dll`, `version.dll`, `dbghelp.dll`, `d3d12.dll`, `wininet.dll`, `winhttp.dll`, or `OptiScaler.asi` |
| `--gpu <TYPE>` | GPU vendor — `nvidia` / `amd` / `intel` (skips detection prompt) |
| `--spoofing <BOOL>` | DLSS spoofing — `on` / `true` / `off` / `false` |
| `--optipatcher` | Force OptiPatcher download |
| `--no-optipatcher` | Skip OptiPatcher check entirely |
| `--delete-old` | Auto‑delete conflicting old files without asking |
| `--uninstall` | Remove all OptiScaler‑related files |
| `-y` / `--yes` | Answer *yes* to every prompt (fully headless) |
| `--dry-run` | Show what would be done, make no changes |
| `-h` / `--help` | Print help |
| `-V` / `--version` | Print version |

## Interactive flow

When invoked without flags, SetOpti mirrors the original `setup.bat` flow:

1. **Check** — verifies `OptiScaler.dll` is present
2. **Cleanup** — detects old conflicting files (nvapi64.dll, orphan DLLs, …)
3. **Unreal Engine** — warns if an `Engine/` folder is found
4. **Filename** — menu to pick the rename target
5. **Wine** — detects Wine, skips GPU/spoofing prompts
6. **GPU** — detects Nvidia driver, asks vendor
7. **Spoofing** — AMD/Intel users choose DLSS spoofing
8. **OptiPatcher** — checks connectivity + game support, offers download
9. **Rename** — renames `OptiScaler.dll` and creates `Remove OptiScaler.bat`
10. **Cleanup** — deletes the executable after exit (Windows)

## Building from source

```bash
git clone https://github.com/realdody/setopti.git
cd setopti
cargo build --release
# binary is at target/release/setopti (or setopti.exe on Windows)
```

### Dependencies

- [clap](https://crates.io/crates/clap) — argument parsing
- [colored](https://crates.io/crates/colored) — terminal colours
- [ureq](https://crates.io/crates/ureq) — lightweight HTTP client (TLS via rustls)

## Why Rust?

| Benefit | Detail |
|---------|--------|
| **Single binary** | No PowerShell, no Python, no Node — just drop the `.exe` in the game folder |
| **Cross‑platform** | Same codebase compiles for Windows, Linux, and macOS |
| **Fast** | Cold start in ~5 ms |
| **Small** | Release binary ~1.5 MB (with LTO, stripped) |
| **Safe** | No memory bugs, no VBScript injection, no fragile batch logic |

## License

MIT — see [LICENSE](LICENSE).
