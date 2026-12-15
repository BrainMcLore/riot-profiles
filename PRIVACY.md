# Privacy and local data

Riot Profiles is a local Windows launcher, not a cloud account service. It has no analytics endpoint or built-in account synchronization. It does not collect Google or Riot passwords. Sign in only inside the official app or service.

## What stays on the PC

- `%LOCALAPPDATA%\RiotProfiles` holds preferences, profile IDs and names, launcher state and, when installed locally, Android SDK packages and installation receipts.
- `data\avd` holds the virtual devices. Device storage and Quick Boot snapshots can contain sensitive account sessions, app data and notifications. Profile separation is not encryption or a security barrier against someone with access to the same Windows account.
- Both an explicit phone import and a Play install within an emulator profile may save a local copy for future profiles in `data\owner-mobile.zip`. New profiles may install the compatible package automatically. The cache uses a Windows DPAPI-protected integrity record and file digests. Legacy archives with no valid integrity proof are not used.
- Optional application caches contain installable package files and verification metadata. Their integrity checks do not encrypt all local files. A profile shortcut can reveal the profile name, its ID and the EXE location.
- Google tools may also maintain emulator diagnostics, ADB keys and device authorizations outside the launcher folder.

Do not upload your launcher data directory, snapshots, APK caches, ADB keys or an unredacted desktop screenshot to a public issue. Back up files securely only after closing all virtual devices.

## When a device or network is used

- **Install Android** contacts Google's SDK repository over HTTPS to read the package list and license terms. Package downloads require confirmation. If the approved list changes, review the new plan. A complete existing SDK can be reused without this step.
- **Local file** stages just the selected package for verification and installs it into the chosen profile. It does not upload it, add it to the shared phone cache or copy sign-in sessions. The original file remains where you supplied it. The launcher retains verification metadata in that profile. Optional Android Build Tools setup contacts the official Google repository and requires its own confirmation. Java is supplied separately. Local paths supplied via command line may be visible to local process monitors or shell history.
- **Import via USB** uses Android Debug Bridge (ADB) after explicit selection. It reads device and package information for compatibility, checks the installed application and copies package files, not the phone's private app data. USB debugging grants the trusted PC broader access than this feature needs. Use a PC you control, disable debugging afterwards and revoke authorization on the phone when appropriate.
- The emulator, Google Play, Android services and Riot Mobile may communicate independently with their providers, including in the background. Their sign-in, data handling and device checks are outside the launcher's control.

## Removal

Deleting a profile removes its local virtual device and does not delete online accounts. Shared caches and the SDK may remain. Removing the portable EXE does not remove any profile data. To retire the whole setup, close all Android instances and the launcher, back up anything you need, then remove only the dedicated local Riot Profiles folder and obsolete shortcuts. Do not remove a shared SDK used by other software. This is not a secure erase.
