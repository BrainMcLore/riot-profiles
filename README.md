# Riot Profiles 🚀

Keep a separate Android device for each Riot Mobile account and reopen it from a desktop shortcut.

[Русский](README.ru.md) · [Українська](README.uk.md) · [Português](README.pt-PT.md)

**[Download for Windows x64 · 1.0.0](https://github.com/BrainMcLore/riot-profiles/releases/download/v1.0.0/RiotProfiles-1.0.0-Windows-x64.zip)** · [Checksums](https://github.com/BrainMcLore/riot-profiles/releases/download/v1.0.0/SHA256SUMS) · [Source](https://github.com/BrainMcLore/riot-profiles/releases/download/v1.0.0/RiotProfiles-Source.zip)

![Choose a profile in the native Windows launcher](docs/images/launcher.png)

An independent, native Windows launcher for separate Android profiles. Each profile has its own apps and sign-ins. The Windows interface is written in Rust with egui and OpenGL, without a browser, WebView or Python runtime. Android runs separately in Google's emulator. No affiliation with Riot Games or Google.

## First launch

1. Use 64-bit Windows 10 or 11 on Intel/AMD with hardware virtualization, a supported hypervisor and a working graphics driver. Allow 15 GB free for the first profile and additional space for each new virtual device.
2. **Check the source of the ZIP before opening it.** This build is unsigned. Compare its SHA-256 with a trusted copy of the release hash. The included `SHA256SUMS` detects accidental changes but does not authenticate the publisher.
3. Extract the entire ZIP into a new permanent folder and run **RiotProfiles.exe**. No installer is needed. Existing local profiles and a complete local Android SDK are reused. Stop the old launcher and its Android windows first, back up your data, and recreate old shortcuts so they point at the new EXE.
4. If Android is missing, choose **Install Android**. This retrieves Google's package list and terms. Review the licenses before installing. The download is roughly 2 GB and varies by version. The launcher can open offline; downloading packages and signing into services require a connection.
5. Choose **New profile**, name it and use one of the methods below. For an existing installation, select **Open Riot Mobile**. The first boot can take several minutes. Sign in to Riot yourself, inside Android.

## Install from a local file

Select the destination profile first. Choose **Local file** or drop one file onto the panel. Check the profile name, then choose **Verify and install**. The launcher verifies the files before starting Android, installs only into that profile and opens Riot Mobile. It does not import your sign-in, populate the phone cache or send your file to a download site.

Use a legally obtained standalone APK or a compatible flat APKM set with x86_64 code for Android 13. An ARM-only package will not work. Local verification needs a trusted JDK 17+ with `JAVA_HOME` set, and Android Build Tools. If missing, approve the separate Build Tools 35.0.0 setup after reviewing the Google license.

![Drop a file, check the selected profile and confirm](docs/images/local-install.gif)

[Static screenshot](docs/images/local-install.png) · [Compatibility and setup guide](docs/LOCAL_PREPARATION.md)

## Other installation options

The ZIP includes no Android SDK, Riot Mobile APK, accounts or snapshots. Instead of a local file, you can:

- **Open Google Play** in Android and install Riot Mobile if available. Google may require sign-in.
- **Import via USB** for a new profile. Use only your own Android 12+ phone with Riot Mobile installed by Google Play. Connect just that device, temporarily enable USB debugging, approve this trusted PC on the phone and confirm the import. Disable debugging afterwards. This copies application files, not user data. The signer is compared with the phone's copy, not an independently pinned Riot certificate.

A phone import or a successful Google Play installation in a profile can populate the same local `data\owner-mobile.zip` cache. New profiles can reuse a compatible copy. Legacy ZIPs without a valid local integrity proof are not accepted. The proof is tied to the Windows user; it is not a publisher signature.

A compatible phone copy can avoid Google sign-in **in the emulator for installation**. ARM-only apps may not run on the x86_64 image. Store availability, device checks and account requirements are controlled by Google and Riot; the launcher cannot bypass them.

## Everyday use

- Reopening a running profile avoids a second boot. Choose **Close Android**, then wait for the state to finish saving before reopening. Quick Boot is best effort. Use **Cold boot** if restoring a snapshot fails.
- **Delete profile** permanently removes that profile's device data. Removing the portable EXE alone leaves data under `%LOCALAPPDATA%\RiotProfiles`. Back up only while all emulators are stopped. See [Privacy](PRIVACY.md).
- Shortcuts launch one profile. If app setup is needed, open the launcher first. Moving the EXE requires recreating shortcuts.

## Offline SDK and command line

The launcher first checks `%LOCALAPPDATA%\RiotProfiles\sdk`. If incomplete, `RIOT_PROFILES_SDK` can point at an absolute path to your existing trusted SDK. It must include:

- `emulator/emulator.exe`
- `platform-tools/adb.exe`
- `system-images/android-33/google_apis_playstore/x86_64/` with `system.img` and `vendor.img`

`RiotProfiles.exe --profile <id> --import-local "D:\Apps\RiotMobile.apk"` verifies and installs a user-selected file in one existing profile. The profile ID is the 32-character identifier used in the shortcut. Use an absolute local path. This command requests installation immediately, without a confirmation dialog. `--cold` and `--setup` cannot be combined with `--import-local`.

`RiotProfiles.exe --setup` opens the setup UI. `--profile <id> [--cold]` opens an existing profile without a Google Play prompt. `--quiet` suppresses error dialogs. `--smoke-test` tests the embedded icon and translations without booting Android.

## Build and verification

Extract `RiotProfiles-Source.zip` or use a clean checkout. Use 64-bit PowerShell 7.2+, Rust 1.98+ for `x86_64-pc-windows-msvc`, Visual Studio C++ Build Tools and a Windows SDK with x64 `rc.exe`. Run:

```powershell
./build.ps1
# Or, with Cargo dependencies cached and no network:
./build.ps1 -Offline
```

The script uses the lockfile, checks the native executable and its imports, runs release tests and writes the portable ZIP, source ZIP and `SHA256SUMS` under `release`. It never signs or publishes. Automated launcher tests use synthetic profiles and Android tools. They do not prove live store availability, Google downloads, physical-device import or successful account sign-in. See [third-party notices](THIRD_PARTY.md) and [license](LICENSE).
