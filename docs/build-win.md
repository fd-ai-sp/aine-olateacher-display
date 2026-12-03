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
Or run the corresponding `prerequisites-win` section in [the justfile](../../justfile) in a MSYS2 terminal manually.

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

Build with the development profile and start the classroom from the build directory with the UCRT64 runtime on PATH. Include the x64 WebView2Loader.dll from the Cargo build in the runtime directory. Development runs as the signed-in user. The classroom, the component library and the inbox all open in the same executable.

## Windows classroom package

The classroom opens when the GUI starts without arguments. It uses Microsoft Edge WebView2 and the Windows fonts for the approved classroom design. Launching a saved classroom `.rnote` also opens this view. Board saves and verified receipts are kept under the user's local application data directory in `OlaTeacherDisplay`.

After configuring Meson, compile the GUI with Cargo using the Windows GNU toolchain and the UCRT64 environment above. The following PowerShell command packages an existing x64 binary with its GTK libraries, WebView2 loader, schemas, translations and licenses. Set the three input paths to the outputs of that build.

```powershell
python build-aux/portable_classroom.py --binary target/release/rnote.exe --meson-build _mesonbuild --ucrt-prefix C:/msys64/ucrt64 --output target/classroom/OlaWhiteboard-P0-Windows-x64
```

Open `bin/OlaWhiteboard.exe` inside the extracted package. The classroom WebView2 runtime must be installed on the target Windows device.

### Single-file portable EXE

Double-click `OlaWhiteboard-Portable-x64-v<version>.exe` in a writable folder on 64-bit Windows. The launcher opens the whiteboard using the computer's Microsoft Edge WebView2 Runtime. If the runtime is missing, the launcher directs the user to the offline installer. The launcher extracts the whiteboard into a temporary directory and removes the session files on exit.

Saved boards are in `OlaWhiteboardData\OlaTeacherDisplay` beside the EXE. Each portable folder can open its own window alongside the installed whiteboard. To move saved work to another computer, close the whiteboard and copy the EXE and the entire `OlaWhiteboardData` folder together.

Build with NSIS 3 from the payload produced by `portable_classroom.py`. Keep the shared WebView2 loader DLL in the payload.

```powershell
$payload = (Resolve-Path 'target/classroom/OlaWhiteboard-P0-Windows-x64').Path
& makensis.exe /INPUTCHARSET UTF8 "/DClassroomPayload=$payload" build-aux/classroom_portable.nsi
```

The EXE is written beside the classroom payload directory. The Windows workflow also supplies it as the `ola-whiteboard-portable-x64` artifact.

## Building the Installer

The installer runs under the current Windows account and defaults to `%LOCALAPPDATA%\Programs\OlaWhiteboard`. It includes a private x64 WebView2 Fixed Version Runtime in `bin\WebView2`. The installed whiteboard uses that copy, including when launched from a shortcut or a saved board. Installation and local board use work offline. Update the pinned runtime when rebuilding the installer. [Microsoft's Fixed Version distribution instructions](https://learn.microsoft.com/microsoft-edge/webview2/concepts/distribution#the-fixed-version-runtime-distribution-mode)

Download the x64 Fixed Version CAB and extract it with Windows `expand.exe`. Pass the directory containing `msedgewebview2.exe` and the same classroom payload to Inno Setup. The resulting file is `OlaWhiteboard-User-Setup-x64-v<version>.exe` beside the payload directory. [Microsoft WebView2 downloads](https://developer.microsoft.com/microsoft-edge/webview2/#download-section)

```powershell
$payload = (Resolve-Path target/classroom/OlaWhiteboard-P0-Windows-x64).Path
$cab = Get-Item 'Microsoft.WebView2.FixedVersionRuntime.158.0.4370.45.x64.cab'
$dest = New-Item -ItemType Directory -Force 'target/classroom/webview2'
& "$env:SystemRoot/System32/expand.exe" $cab.FullName '-F:*' $dest.FullName
$runtime = (Resolve-Path (Join-Path $dest.FullName $cab.BaseName)).Path
& ISCC.exe "/DClassroomPayload=$payload" "/DFixedRuntime=$runtime" build-aux/rnote_inno.iss.in
```

For a Meson build, supply the extracted runtime as an absolute Windows path in the MSYS2 shell. The Windows installer workflow downloads and verifies the pinned CAB automatically.

```bash
export OLA_WEBVIEW2_FIXED_RUNTIME="$(cygpath -aw target/classroom/webview2/Microsoft.WebView2.FixedVersionRuntime.158.0.4370.45.x64)"
meson compile rnote-gmo -C _mesonbuild
meson compile build-installer -C _mesonbuild
```

If successful, the generated installer will be located at `_mesonbuild/rnote-win-installer.exe`.
If you did not install msys2/ucrt64 into the default directory (`C:\msys64\ucrt64`),
then you will have to adjust the meson option called `win-build-environment-path` prior to building.

```bash
meson configure -Dwin-build-environment-path='C:\path\to\msys64\ucrt64' _mesonbuild
```

Likewise, you can adjust the output name of the installer using the `win-installer-name` option
(which defaults to `rnote_installer`).
