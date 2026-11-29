# InputSwitch: technical notes

This is the developer and power-user companion to the [user guide](../README.md). It covers building, how the app works inside, the settings file, command-line options and developer tools.

---

## Contents

- [Building](#building)
- [Versioning and releases](#versioning-and-releases)
- [Tests and CI](#tests-and-ci)
- [Project layout](#project-layout)
- [How it works](#how-it-works)
- [The settings file](#the-settings-file)
- [Translations](#translations)
- [Command-line options](#command-line-options)
- [Input codes reference](#input-codes-reference)
- [Developer tool: window screenshots](#developer-tool-window-screenshots)
- [Known limitations](#known-limitations)

---

## Building

You need **Rust** with the MSVC toolchain (and so the Visual Studio C++ build tools). `rust-toolchain.toml` pins the Rust version, and rustup installs it on the first build. There are no dependencies at all: no crates, not even Windows binding crates.

```
cargo build --release          # target\release\InputSwitch.exe
cargo test --release           # unit tests
cargo clippy --release         # lints (CI treats warnings as errors)
```

The result is a single exe of about 0.4 MB that needs nothing else installed. For Arm64, add the target once (`rustup target add aarch64-pc-windows-msvc`) and build with `--target aarch64-pc-windows-msvc`.

The running app locks `InputSwitch.exe`, so exit it from the tray before rebuilding. `cargo check` or `cargo clippy` checks the code while it's running.

## Versioning and releases

The version lives in one place: `version` in `Cargo.toml`. It follows [semantic versioning](https://semver.org/): bump the patch number for fixes, the minor for new features, and the major for breaking changes. `build.rs` stamps it into the exe's version resource, with the git commit appended to the product version, e.g. `0.3.0+d3e334f…`. The app shows the version in the tray menu, at the bottom of the main window's left-hand pane, and in the diagnostic report (`src/sys.rs`).

Releases are **built once**. Every merge to `main` packages the release files, and tagging that commit publishes exactly those files, with nothing rebuilt.

**To cut a release:**

1. In a pull request, bump `version` in `Cargo.toml` (e.g. `0.3.0` → `0.4.0`) and merge it once CI passes.
2. Wait for CI on `main` to pass for the merge commit.
3. Tag the merge commit and push the tag:
   ```
   git checkout main && git pull
   git tag v0.4.0
   git push origin v0.4.0
   ```

Tags must be plain `vMAJOR.MINOR.PATCH`. The release is a full release marked **Latest**. To make one a pre-release, edit it on GitHub afterwards and tick **Set as a pre-release**. Suffixed tags such as `v0.4.0-beta.1` are refused, because the version is built into the files when they land on `main`, before any tag exists.

**On every push to `main`**, CI (see [Tests and CI](#tests-and-ci)) builds the exe for **x64** and **Arm64**, and launch-tests the x64 one. It then zips both with `SHA256SUMS.txt`, and keeps them on the run as the `release-files` artifact for **90 days**.

**On a version tag**, the **Release** workflow (`.github/workflows/release.yml`):

1. checks the tag is `vMAJOR.MINOR.PATCH` and matches `version` in `Cargo.toml`;
2. finds the successful CI run on `main` for the tagged commit, and stops if there isn't one;
3. downloads that run's `release-files`;
4. checks both zips are present, the checksums match, and each exe's version stamp is exactly `<version>+<tagged commit>`;
5. creates the GitHub release with the zips, `SHA256SUMS.txt` and generated notes (merged pull requests and a link to the full changelog).

Write the release notes afterwards, in Markdown, and put them on the release with `gh release edit v0.4.0 --notes-file notes.md`.

This takes about a minute. If it stops, the error says why. The usual causes are:

- **Tagging a commit that isn't on `main`:** tag the merge commit instead.
- **Tagging before CI on `main` has finished:** delete the tag and tag again once CI has passed.
- **Release files older than 90 days:** push a new commit to `main` and tag that.

| Release file | For |
|---|---|
| `InputSwitch-<version>-win-x64.zip` | Most PCs. |
| `InputSwitch-<version>-win-arm64.zip` | Arm laptops (e.g. Snapdragon). |
| `SHA256SUMS.txt` | Checksums for the zips. |

To redo a release, delete the release and its tag (`gh release delete v0.4.0 --cleanup-tag --yes` and `git tag -d v0.4.0`), then tag again.

Keep the repository private or internal to the company's GitHub organisation, so releases are only visible to colleagues. Check with the AI Engineering team before making it more widely available.

## Tests and CI

Neither kind of test needs monitors, and neither changes anything on the machine.

| Test | What it checks | Run locally |
|---|---|---|
| **Unit tests** (`#[cfg(test)]` modules in `src/`) | Capabilities parsing (with real Dell strings), EDID parsing, setup matching, hotkey names, the settings file (round trip, older files, encodings, JSON edge cases), and the language files (see [Translations](#translations)). | `cargo test --release` |
| **Launch** (`tests/launch-smoke.ps1`) | Starts the real exe. `--diagnose` writes a report; `--settings` opens the main window and it renders (found through UI Automation); no error dialog appears; the app stays up. Saves the report, plus a screenshot if `-Capture` points at WindowCapture (CI doesn't use this). | `pwsh tests/launch-smoke.ps1 -Exe target\release\InputSwitch.exe` |

The launch test sets `INPUTSWITCH_CONFIG_DIR` to a throwaway folder. The app then uses that folder for its settings, and a separate single-instance lock, so the test never touches your real settings and runs fine while your own copy is in the tray. It never switches an input.

The **CI** workflow (`.github/workflows/ci.yml`) runs on every pull request to `main`, every push to `main`, and on demand. It's a single job, **Build and test**, on `windows-latest`. Each binary is built once, and the launch test runs against the file that ships:

1. clippy (warnings are errors) and the unit tests;
2. builds the **x64** exe and launch-tests it;
3. on pushes to `main` only: also builds the **Arm64** exe, zips both with checksums, and keeps them as the `release-files` artifact (see [Versioning and releases](#versioning-and-releases)). To test this step on another branch, run the workflow by hand (**Actions → CI → Run workflow**) with **package** ticked.

Apart from the release files, nothing is uploaded; everything is in the run log. If a launch check fails, the test prints the diagnostic report into the log.

**Require it before merging.** In the repository's **Settings → Rules → Rulesets** (or **Branches → Branch protection rules**), add a rule for `main` that requires a pull request, and requires the status check **Build and test** to pass. Optionally, also block direct pushes and force-pushes to `main`. CI can't enforce this itself; the rule has to be set in GitHub.

## Project layout

| Path | Contents |
|---|---|
| `src/main.rs` | Entry point: crash log, `--diagnose`, single-instance check, `--settings`. |
| `src/tray.rs` | The tray icon and menu, display-change handling, choosing the active configuration, hotkey registration, notifications. |
| `src/config.rs`, `src/json.rs` | The settings model and file, and a small JSON reader and writer for it. |
| `src/matcher.rs` | Which configuration fits the connected monitors. |
| `src/hotkey.rs`, `src/reserved.rs` | Hotkeys (key and modifiers, and their names in the file), and the Windows shortcuts warned about when saving one. |
| `src/monitors/` | Enumeration (CCD API) and identities (`edid.rs`), input codes and capabilities parsing (`inputs.rs`), DDC/CI (`ddc.rs`), and the switch, toggle and cycle logic (`switch.rs`). |
| `src/main_window/` | The main window: layout, the configurations list, and the Monitors and Hotkeys cards. |
| `src/settings_window.rs` | The Settings dialog: language, theme, Start with Windows, notifications. |
| `src/i18n.rs`, `lang/*.txt` | Translations: the language files (built into the exe) and looking text up in them. |
| `src/hotkey_editor/` | The hotkey editor, its key-capture box (Win key included, via a short-lived keyboard hook) and its inputs list. |
| `src/ui/` | A small Win32 UI toolkit with a Fluent look: the theme (light and dark, accent colour), fonts, drawing, owner-drawn buttons, check boxes, switches and drop-downs, text boxes, themed dialogs, a scrolling card panel, and a mailbox for messages from background threads. |
| `src/ffi/` | Hand-written Windows API declarations, only what's used, grouped by area. |
| `src/sys.rs`, `src/registry.rs`, `src/diagnose.rs` | Version, ids, time and Start with Windows; registry access; the `--diagnose` report. |
| `build.rs` | Embeds `app.manifest` (Common Controls 6, per-monitor DPI awareness) and writes the resource file with the icon (`assets/InputSwitch.ico`) and version information, with no resource compiler. |
| `tests/launch-smoke.ps1` | The launch test. |
| `tools/WindowCapture/` | Developer screenshot tool (a separate C# project, not part of the app). |
| `.github/workflows/` | CI (`ci.yml`) and release (`release.yml`). |

The release profile optimises for size: `opt-level = "z"`, LTO, one codegen unit, abort on panic, symbols stripped. A panic writes `crash.txt` to the settings folder, since a windowed app has nowhere to print it.

## How it works

### Switching inputs

InputSwitch sends the VESA MCCS **Input Select** command, VCP code `0x60`, over **DDC/CI**. It uses the Windows monitor-configuration API in `dxva2.dll`:

- `GetPhysicalMonitorsFromHMONITOR`
- `SetVCPFeature`
- `GetVCPFeatureAndVCPFeatureReply`, which reads the current input
- `CapabilitiesRequestAndCapabilitiesReply`, which lists the supported inputs, parsed from the `vcp(… 60(…) …)` section of the capabilities string

All DDC/CI traffic is serialised behind a single lock, because the I²C bus is slow and some monitors misbehave under concurrent requests. Reads and writes are retried up to three times. Capabilities requests can take a second or two, so the UI makes them off the UI thread.

### Identifying monitors

The CCD API (`QueryDisplayConfig` / `DisplayConfigGetDeviceInfo`) gives each active display path's:

- GDI device name (`\\.\DISPLAYn`), used to find its `HMONITOR` for DDC/CI;
- monitor device path, used to find its cached EDID under `HKLM\SYSTEM\CurrentControlSet\Enum\DISPLAY\<model>\<instance>\Device Parameters\EDID`;
- output technology, used to recognise the laptop's built-in panel (internal, LVDS, embedded DisplayPort/UDI).

A monitor's ID is `<manufacturer><product code>#<serial>`, e.g. `DELD0D9#BPG5ZT2`, using the EDID serial descriptor if present, otherwise the numeric serial. That way it follows the monitor across docks and ports, and tells apart identical models. A monitor with no serial falls back to `<model>@<device instance>`, which is stable per port.

### Choosing a configuration

A setup's **fingerprint** is the set of IDs of the connected *external* monitors. The built-in panel is excluded, so lid open/closed doesn't matter. `matcher::find`:

1. returns a configuration whose monitor set **equals** the fingerprint (the first in list order if several);
2. otherwise considers configurations whose monitor set is a **superset** of the fingerprint. This handles a monitor that's switched off, or one that drops off after being switched to another source. It prefers the currently active configuration, then the one with the fewest monitors, then the oldest;
3. otherwise reports an unknown setup. The tray then creates a configuration for it with hotkeys disabled. On the very first run (no configurations at all) it opens the main window; otherwise it shows a notification.

An empty fingerprint (no external monitors) matches nothing and creates nothing.

### Detecting changes

Re-evaluation is triggered by `WM_DISPLAYCHANGE` and `WM_DEVICECHANGE`, received on a hidden top-level window (message-only windows don't receive these broadcasts). It's also triggered by resume from sleep and by session unlock. Events are debounced for 2.5 seconds, because docking produces a burst of them as monitors come up one at a time.

### Hotkeys

Hotkeys are registered with `RegisterHotKey` (with `MOD_NOREPEAT`) on the hidden window, and only for the active configuration when it's enabled. A combination must include Ctrl, Alt or Win, or be F13–F24. All hotkeys are unregistered while the hotkey editor is open, so combinations can be recorded and an accidental press won't switch a screen. They're registered again as soon as it closes. The key box only records once the user clicks or tabs into it; while it's listening, a short-lived low-level keyboard hook stops Windows acting on the Win key. On Save, the editor refuses combinations Windows or another app already owns, and warns about known Windows shortcuts.

A binding with one input sets that input. With several inputs, it reads the current input and moves to the next in the list, wrapping around. If the monitor doesn't answer, as some don't right after a switch, it uses the input it last set. If the current input isn't in the list, it goes to the first.

### User interface

- **Plain Win32, no framework.** Windows, controls and dialogs are created with the Windows API and drawn with GDI. Buttons, check boxes, switches, drop-downs and cards are owner-drawn in a WinUI-like style, with Segoe Fluent Icons glyphs.
- **Light and dark.** The palette follows Windows' app mode and accent colour, live, unless the `Theme` setting overrides it. Title bars use a documented DWM attribute; dark scroll bars, edit boxes and menus use uxtheme functions exported only by ordinal (the ones Explorer uses). If those are missing, those controls stay light.
- **Per-monitor DPI.** Layout is written at 96 DPI and scaled; fonts are recreated when a window moves to a monitor with a different DPI.
- **Background work.** DDC/CI is slow, so reading inputs, detecting capabilities and switching run on threads. They report back through a mailbox (`ui::Mailbox`): a queue plus a posted window message, with a generation number so results meant for a window that has since closed are dropped.
- **Window state** lives in a thread-local slot that's lent out for one message at a time (`ui::Slot`). Messages that arrive while it's lent out, such as those a window sends itself while changing its own controls, skip the window's handling. Painting can't be skipped, so what the main window's background and configurations list are drawn from is kept in separate snapshots that are always readable, even while a dialog opened from the window is showing.
- **The main window saves as you go.** There's no draft and no Save button. After every change, it posts a copy of the configuration to the tray, which saves it, re-matches the active configuration, and re-registers the hotkeys. Typed names are committed shortly after typing stops, and on close. While the window is open, the tray doesn't create new configurations or show "setup changed" notifications, so the list doesn't change under the user; that happens when it closes. Registration failures are only reported when they change, not on every edit.

## The settings file

Stored at `%APPDATA%\InputSwitch\config.json`, or in the folder named by the `INPUTSWITCH_CONFIG_DIR` environment variable if it's set. An instance with its own folder also gets its own single-instance lock. It's written atomically (to a temporary file, then moved into place). If it can't be read, it's kept as `config.json.bad` and the app starts with fresh settings.

```json
{
  "Profiles": [
    {
      "Id": "55daf5ea8adb41cbae76cdfb224b8d9c",
      "Name": "Work",
      "Enabled": true,
      "CreatedUtc": "2026-11-11T12:47:11Z",
      "Monitors": [
        {
          "MonitorId": "DELD0D9#BPG5ZT2",
          "Name": "DELL P2419H",
          "Model": "DELD0D9",
          "Serial": "BPG5ZT2",
          "SupportedInputs": [ 1, 15, 17 ]
        }
      ],
      "Bindings": [
        {
          "Id": "ad46d3cbe74d4227a47f209b3a8b712b",
          "MonitorId": "DELD0D9#BPG5ZT2",
          "Hotkey": { "Modifiers": "Alt, Control", "Key": "M" },
          "Inputs": [ 15, 17 ]
        }
      ]
    }
  ],
  "ShowNotifications": true,
  "Theme": "System",
  "Language": "en"
}
```

- `Theme` is `System` (follow Windows, the default when it's missing), `Light` or `Dark`, as chosen in **Settings**.
- `Language` is a language code from `src/i18n.rs` (`en`, `af`). It's `en` when missing, and an unknown code shows English.
- `SupportedInputs` and `Inputs` are VCP 0x60 codes in decimal (15 = `0x0F` DisplayPort 1, 17 = `0x11` HDMI 1).
- `Key` is a .NET `Keys` name, as older (C#) versions of InputSwitch wrote it, so their settings files load unchanged. `Modifiers` is any combination of `Alt`, `Control`, `Shift` and `Win`.

**Start with Windows** writes a `InputSwitch` value under `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`. No admin rights are needed.

## Translations

All the text the app shows comes from language files in `lang/`: plain UTF-8 text, one `key = text` line each, so translating needs nothing but a text editor. They're built into the exe with `include_str!`, so nothing extra ships.

```
# Comments start with #.
tray.exit = Exit
notify.hotkeys = {count} hotkeys active.
```

- Keys are grouped by where the text appears (`tray.`, `main.`, `editor.`, `settings.` and so on).
- `{name}` placeholders are filled in by the app; a translation can move them, but must keep them all. `\n` is a line break.
- English (`en.txt`) is the reference. A key missing from another language falls back to English, and a key missing from English shows as the key itself.
- `i18n::t("key")` looks text up; `i18n::tf("key", &[("name", &value)])` fills in placeholders. The language can change while the app runs: the main window and Settings dialog redraw their text straight away.

**To add a language,** copy `en.txt` to `<code>.txt`, translate it, and add a line to `LANGUAGES` in `src/i18n.rs` (its code and its name in that language). `cargo test` then checks it: every key must exist in English with the same placeholders, every English key must be translated, and every key the code uses must be in `en.txt`.

What isn't translated: the settings file's keys and values, the `--diagnose` report (it's for support), key names on key caps (Ctrl, Alt, Shift, Win), and input names such as HDMI 1.

## Command-line options

| Option | What it does |
|---|---|
| `--settings` | Starts with the main window open. |
| `--diagnose [file]` | Writes a read-only report for each monitor: ID, model and serial, GDI device, current input, supported inputs and the raw capabilities string. It also shows the configuration that would match. With no file it opens in Notepad. It never changes an input. |

## Input codes reference

Standard MCCS VCP `0x60` values. Monitors implement a subset, and some manufacturers use their own codes.

| Code | Input | | Code | Input |
|---|---|---|---|---|
| `01` | VGA 1 | | `0C` | Component 1 |
| `02` | VGA 2 | | `0D` | Component 2 |
| `03` | DVI 1 | | `0E` | Component 3 |
| `04` | DVI 2 | | `0F` | DisplayPort 1 |
| `05` | Composite 1 | | `10` | DisplayPort 2 |
| `06` | Composite 2 | | `11` | HDMI 1 |
| `07` | S-Video 1 | | `12` | HDMI 2 |
| `08` | S-Video 2 | | `19` | USB-C (seen on Dell U2725QE) |
| `09`–`0B` | Tuner 1–3 | | `1B` | USB-C (seen on Dell U2723QE) |

To use an input a monitor doesn't list, open the hotkey editor, type its code in **Other input code (hex)** and click **Add**. Monitor manuals and forums often give the exact codes for a model.

USB-C has no standard code. The two listed are what those Dell models report. New names go in `src/monitors/inputs.rs`.

## Developer tool: window screenshots

`tools/WindowCapture` saves a window to PNG using **Windows.Graphics.Capture**. Use it rather than GDI screen copies (`Graphics.CopyFromScreen` / `BitBlt`), which can return blank images for composited windows. It captures windows even when they're covered, and never brings them to the front.

```
dotnet build -c Release tools\WindowCapture
tools\WindowCapture\bin\Release\net10.0-windows10.0.22621.0\WindowCapture.exe --pid <id> --list
tools\WindowCapture\bin\Release\net10.0-windows10.0.22621.0\WindowCapture.exe --pid <id> [--title <title>] --out shot.png
tools\WindowCapture\bin\Release\net10.0-windows10.0.22621.0\WindowCapture.exe --monitor --out screen.png
```

`--monitor` captures the whole primary monitor. Use it for things that aren't an app's own window, such as Windows notifications.

Windows are listed and searched front to back, so when a dialog shares its owner's title ("InputSwitch"), the dialog is the one captured. It targets `net10.0-windows10.0.22621.0`, which uses Microsoft's Windows SDK projection, to get the WinRT capture APIs.

It's a small C# project of its own (it needs the .NET 10 SDK); the app doesn't use it. When driving the UI from a test script, list the open windows first: a message posted to a button clicks it even behind an open modal dialog.

## Known limitations

- Monitors that don't implement DDC/CI, or docks, KVMs and adapters that don't pass it through, can't be controlled.
- Whether a monitor still accepts commands on an input it isn't currently showing depends on the model.
- In clone (duplicate) mode, mapping a physical monitor to its handle relies on the order Windows reports them.
- Many `Win +` combinations are reserved by Windows and can't be registered.

