# Third-party components

Riot Profiles source code is available under the [MIT license](LICENSE). The launcher icon and its source are covered by `assets/LICENSE.txt` in the source archive.

The Windows package includes `THIRD_PARTY_LICENSES.txt`. It lists Rust packages resolved for the Windows x64 target from `Cargo.lock`, including build dependencies, and collects available license and notice files. The list may include packages not linked into the final EXE. The native interface uses eframe, egui and their bundled fonts. The release includes the matching application source; building requires a Rust toolchain and the locked dependencies.

Android, the Android SDK, Build Tools (including apksigner and aapt2), Android Emulator, ADB, Google Play and the Android system image are provided separately under Google's applicable licenses. The user must review any terms presented during setup. A compatible Java runtime or JDK for local verification is also supplied separately and subject to its own terms. Riot Mobile is distributed separately and is not included in this package. Do not redistribute personal application caches, virtual devices or third-party SDK files with the launcher.

Riot Games and Riot Mobile are names or marks of their respective owner. Android and Google Play are trademarks of Google LLC. Riot Profiles is an independent utility, not sponsored, endorsed or supported by either company.
