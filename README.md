# OpenCode Go Quota

Windows notification-area app that tracks your OpenCode Go quota. It shows the three limits (5-hour window, week, month) in a ring icon, a detail panel and Windows notifications.

It is written in Rust with the [Rune](https://github.com/anomalyco/rune) UI framework from Anomaly.

## Overview

Panel open, with the taskbar widget:

![OpenCode Go panel](docs/panel.png)

Widget alone on the taskbar, panel closed:

![OpenCode Go taskbar widget](docs/widget.png)

## Features

- Tray icon drawn as a coloured ring: green below the alert threshold, orange above it, red at the limit or when the quota is blocked. A badge in the middle shows which window it is: `5H`, `W` (week) or `M` (month).
- **Taskbar widget** (like TraySense): a small transparent readout on the taskbar, left of the icons, showing `Go  5H 38 %  W 73 %  M 71 %` in plain text and updating with the quota. It passes clicks through, stays above the taskbar (a thread raises it back every 700 ms, because Explorer comes back in front), follows the chosen screen and adapts the text colour to the light or dark taskbar theme. It hides itself when the taskbar disappears (a fullscreen game or video) and comes back as soon as the taskbar returns. Enabled by default; you turn it on or off from the right-click menu or the Settings page.
- Choice of the shown windows ("Shown windows"): 5-hour window, Week, Month, one or several. The tray icon shows the fullest checked window and its badge. The widget drops noisy windows: a full window hides the shorter windows and shows the time until reset instead of 100 %. Longer windows stay visible, and a 0 % window stays when no window is full. You change it in the right-click menu and in the Settings page.
- Tooltip with the three used percentages.
- Panel on a click on the icon: three gauges (ring, percentage, time before reset, sparkline), 24 h / 7 d history.
- Settings page (button at the top right): theme System / Light / Dark, panel opacity (100, 90, 80 or 70 %), horizontal and vertical position (left, centre, right, top, bottom), choice of the screen when several are connected. The position applies at once and is kept for the next opening.
- Right-click menu on the icon: the three live gauges (remaining percentage and reset time), Open panel, Refresh, check boxes Windows alerts and Launch at login, submenus Theme, Opacity, Shown windows, Position (Horizontal / Vertical), Screen, version number, Quit. The check marks follow the panel settings in both directions.
- Windows notifications when a threshold is crossed (80 % then 95 % by default), once per quota window.
- "Launch at login" setting that writes the `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` entry.
- Automatic read of the OpenCode Go key, with no typing: the Windows `opencode.db` database, then `auth.json`, then the WSL distributions mounted under `\\wsl.localhost`.

## Data sources

- Endpoint: `GET https://opencode.ai/inference/go/v1/usage` with `Authorization: Bearer <Go key>`.
- The OpenCode v2 key lives in the `credential` table of `%USERPROFILE%\.local\share\opencode\opencode.db` (row `integration_id = 'opencode-go'`). Older versions stored it in `auth.json`.
- The app reads these files read-only. It calls the API every 5 minutes (or when the panel opens).
- Samples go to `%LOCALAPPDATA%\opencode-go-quota\history.json` (14 days). Settings go to `settings.json`, alert state goes to `alerts.json`.

## Check the key and the API

```powershell
C:\Users\vasil\AppData\Local\Programs\OpenCodeGoQuota\opencode-go-quota.exe --check
```

Expected output:

```text
Key found: C:\Users\vasil\.local\share\opencode\opencode.db
5 h       :  12 % used (resets in 4 h 32 min)
Week      :  63 % used (resets in 4 h 22 min)
Month     :  66 % used (resets in 11 d 12 h)
```

## Launch at login

```powershell
opencode-go-quota.exe --set-login on
opencode-go-quota.exe --set-login off
```

You can also flip the "Launch at login" switch in the panel.

## Repository layout

The tray app in `src/` brings two crates together, both at `vasilvestre/anytaskbar`:

- `opencode-quota-core`: the core without a user interface, with the usage API call (`api`) and the local credential lookup (`creds`). The Linux COSMIC applet shares it.
- `anytaskbar`: the Windows taskbar widget. It owns the transparent overlay, its placement, the light and dark contrast, the overlap avoidance and the thread that keeps it above Explorer.

The app depends on both by git revision until a tag exists. Their tests run in the `anytaskbar` repository with `cargo test --workspace`. `cargo test` here tests the app.

## Property tests (tear)

The property tests use the [tear](https://github.com/anomalyco/tear) library (`tear-pbt`). It is declared as a dev-dependency in the root `Cargo.toml` and in the `anytaskbar` repository, on the GitHub tag `v0.4.0`. The first `cargo test` downloads the dependency from GitHub.

A property generates varied inputs, often near the bounds, checks a rule on every input and shrinks a failure to the smallest input that still fails. Everything runs through `cargo test`: you need no other tool.

Rules checked:

- `src/icon.rs`: `choose_window` picks an enabled and fullest window, and a `rate-limited` window always wins. `Severity::for_percent` ranks the used percentage and never drops when the percentage rises.
- `src/history.rs`: `History::prune` keeps exactly the samples dated at or after the retention limit, in order, and a second `prune` changes nothing. `Settings::tray_flags` always returns at least one window.
- In the `anytaskbar` repository (`tests/props.rs`): `widget_origin` centres the widget in the taskbar band at the bottom, at the top and on the left, at scales from 1 to 2, and keeps it on the screen. The top taskbar property found a bug: that branch returned `y` without dividing it by the scale. It is fixed in its `src/place.rs`.

Options through environment variables (Bash syntax from WSL):

- `PBT_REPLAY=tpbt2_… cargo test …` replays one exact failure with the `tpbt2_…` token printed on the `Replay natively` line after a failure.
- `PBT_SEED=<seed> cargo test …` runs the search again with the same seed.
- `PBT_MAX_RUNS=500 cargo test …` runs 500 cases per property. `PBT_PROFILE=nightly` runs 1000.
- `PBT_STATS=1 cargo test <filter> -- --nocapture` prints the `collect` label table on a passing run.
- `PBT_FAILURE_DIR=none cargo test …` stops the writes to `.tear-failures/`.

A failure is saved in `.tear-failures/` (ignored by Git) and replayed first on the next `cargo test`. Delete the file after you fix the bug. To keep a known bug without failing the suite, add `#[should_panic(expected = "Minimal counterexample")]` and `.failure_dir("none")` to the test.

Example: run the placement property and see the labels.

```bash
git clone https://github.com/vasilvestre/anytaskbar /tmp/anytaskbar
cd /tmp/anytaskbar
PBT_STATS=1 cargo test --test props widget_origin_stays_inside_the_taskbar_band -- --exact --nocapture
```

Output (the percentages vary with the seed):

```text
    left   :  51.0% (51/100 runs, 51 hits)
    bottom :  49.0% (49/100 runs, 49 hits)
```

## Development

From WSL:

```bash
cd ~/projects/opencode-go-quota
cargo test
cargo build
cargo run -- --snap /tmp/quota.png --scene loaded --theme dark
```

Preview scenes: `loaded`, `error`, `critical`, `settings`, `light80`. The `--snap`, `--tree` and `--script` options come from Rune and render without a display.

## Windows build

### In CI (GitHub Actions)

The `vasilvestre/opencode-go-quota` repository builds the exe on every push to `main` (`.github/workflows/windows.yml`, `windows-latest` runner, MSVC). The exe uses the static CRT and is stripped, so it runs without the Visual C++ Redistributable. The `opencode-go-quota-windows-x64` artifact holds:

- `opencode-go-quota-windows-x64.zip`: the portable exe plus this README. Unzip it and run the exe.
- `opencode-go-quota-setup-<version>.exe`: the per-user installer (Inno Setup, `installer/opencode-go-quota.iss`). It installs to `%LOCALAPPDATA%\Programs\OpenCodeGoQuota`, creates the Start menu shortcut and removes the login entry on uninstall. It is not signed: SmartScreen shows "Windows protected your PC". Click "More info", then "Run anyway".

```bash
gh run list --limit 3
gh run download -n opencode-go-quota-windows-x64
```

A `v*` tag pushes the portable zip and the installer to a GitHub release.

The release build uses the Windows GUI subsystem: starting the exe from Explorer or at login opens no console. The `--check`, `--probe` and `--set-login` options print their output only when standard output is redirected (for example `opencode-go-quota.exe --check > out.txt`) or from an attached console.

### Locally

```bash
~/projects/opencode-go-quota/scripts/build-windows.sh
```

The script copies the sources to `C:\Users\<you>\projects\opencode-go-quota` then runs `cargo build --release`. The executable lands in `target\release\opencode-go-quota.exe`.

### Install the new exe

The exe lives in `%LOCALAPPDATA%\Programs\OpenCodeGoQuota\opencode-go-quota.exe`. To replace the installed exe and restart it:

```powershell
Get-Process opencode-go-quota -ErrorAction SilentlyContinue | Stop-Process -Force
Copy-Item target\release\opencode-go-quota.exe "$env:LOCALAPPDATA\Programs\OpenCodeGoQuota\opencode-go-quota.exe" -Force
Start-Process "$env:LOCALAPPDATA\Programs\OpenCodeGoQuota\opencode-go-quota.exe"
```

The `Run` entry `dev.vasilvestre.opencode-go-quota` handles startup with Windows (the "Launch at login" switch or `--set-login on`).

Next:

```powershell
C:\Users\vasil\AppData\Local\Programs\OpenCodeGoQuota\opencode-go-quota.exe
```
