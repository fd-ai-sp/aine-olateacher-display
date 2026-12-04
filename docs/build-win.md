# Build Instructions for Windows

## Prerequisites

- Install [MSYS2](https://www.msys2.org/).
- Install [Rust](https://www.rust-lang.org/).
- Optional for building the installer: Install [Inno Setup](https://jrsoftware.org/isinfo.php).

> The following instructions assume that the default installation directories were used.

### Path configuration 

Add the Rust binary directory to the MSYS2 `PATH` by adding the following line to `~/.bashrc`.

```bash
export PATH="$PATH:/c/Users/<user>/.cargo/bin"
```

If you installed Inno Setup, append `:/c/Program Files (x86)/Inno Setup 6` to the path as well.

### Dependencies

To install dependencies, install `just` and run the `prerequisites-win` command inside the MSYS2 terminal
```bash
pacman -S just
just prerequisites-win
```
Or run the corresponding `prerequisites-win` section in [the justfile](../justfile) in a MSYS2 terminal manually.

### Configuration

Next, Rust's toolchain needs to be changed.

```bash
rustup toolchain install stable-gnu
rustup default stable-gnu
```

To be able to create symlinks present in the project when its sources are cloned, make sure that the `Developer Mode`
in Windows is enabled.
It doesn't say it, but it enables permissions for users to create symlinks.

Then clone the repository and initialize the submodules.

```bash
git clone -c core.symlinks=true https://github.com/flxzt/rnote
cd rnote/
git submodule update --init --recursive
```

Or (from the ucrt64 terminal):

```bash
MSYS=winsymlinks:native git clone https://github.com/flxzt/rnote.git
git submodule update --init --recursive
```
Verify that you see in `/crates/rnote-ui/po` the four files zh_CN.po, zh_HK.po, zh_SG.po and zh_TW.po as symlinks
(and not as a text file with a single line inside).

For unknown reasons, `libpthread.a` **and** `libpthread.dll.a` exist in `/ucrt64/lib/` and rustc apparently wants to
link with both, resulting in "multiple definitions of pthread\_..." linker errors.
To solve this (in a very hacky way), rename `libpthread.dll.a` to `libpthread.dll.a.bak`.

```bash
mv /ucrt64/lib/libpthread.dll.a /ucrt64/lib/libpthread.dll.a.bak
```

## Building the Application

In the directory that you cloned Rnote into, run the following command to setup meson.

```bash
meson setup --prefix=C:/msys64/ucrt64 _mesonbuild
```

Then, the project can be compiled...

```bash
meson compile -C _mesonbuild
```

...and installed.

```bash
meson install -C _mesonbuild
```

The installed binary can now be executed. It is located at `C:\msys64\ucrt64\bin\rnote.exe` and depends on the
environment provided by MSYS2, so it is not portable.

## Windows classroom development

Build the GTK editor with the Windows GNU toolchain and UCRT64 libraries. Open **菜单** near the lower right for the classroom connection, personal cloud drive, component catalog, and board files. Drag the indicator to adjust its height or dock it at the other edge. The toolbox remembers its placement and the **43 寸** or **56 寸** touch target setting. Find the paper controls under **更多 → 底板设置** and use **框选转几何图** to fit selected ink or a bitmap region.

Windows starts the board save and open dialogs in `%USERPROFILE%\.olabn`. Automatic drafts go into its `drafts` subdirectory. On startup the editor can recover earlier drafts from the previous cache and reopen 「随堂板书」 from the new directory or the earlier `OlaTeacherDisplay` data directory. The editor opens both `.olabn` and `.rnote` boards.

Each run writes a timestamped log under `%USERPROFILE%\.olabn\logs` with the application version, renderer, operation checkpoints, GTK diagnostics and any Rust panic.

## Windows classroom package

After configuring Meson, assemble the binary and the native runtime into a new output directory.

```powershell
python build-aux/portable_classroom.py --binary target/x86_64-pc-windows-gnu/release/rnote.exe --meson-build _mesonbuild --ucrt-prefix C:/msys64/ucrt64 --output target/classroom/OlaWhiteboard-Windows-x64
```

Open `bin/OlaWhiteboard.exe` in the extracted package. Keep the `bin`, `lib`, `share`, and `etc` directories together.

### Single-file portable EXE

Build with NSIS 3 from the native payload.

```powershell
$payload = (Resolve-Path 'target/classroom/OlaWhiteboard-Windows-x64').Path
& makensis.exe /INPUTCHARSET UTF8 "/DClassroomPayload=$payload" build-aux/classroom_portable.nsi
```

The EXE is written beside the payload directory. Keep the adjacent `OlaWhiteboardData` directory for existing portable preferences and recovery files. New local board saves default to the current user's `.olabn` directory.

### Current-user installer

Pass the same payload to Inno Setup. The installer defaults to `%LOCALAPPDATA%\Programs\OlaWhiteboard` and uses the current Windows account.

```powershell
$payload = (Resolve-Path 'target/classroom/OlaWhiteboard-Windows-x64').Path
& ISCC.exe "/DClassroomPayload=$payload" build-aux/rnote_inno.iss.in
```

For the Meson installer target, set `win-build-environment-path` to the UCRT64 prefix and run `meson compile build-installer -C _mesonbuild`. The Windows workflow publishes both artifacts.
