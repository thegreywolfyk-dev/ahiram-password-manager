# Strongbox

Strongbox is a personal, offline-first password manager for **Windows 10 (build 19045 and later) and Windows 11**. Version 1 keeps every secret on this PC. There is no cloud sync and no team vault. Stolen-laptop protection does **not** depend on BitLocker.

This repository is a Tauri desktop app: a Rust backend and a React/TypeScript interface. The vault database is a SQLCipher file. Item titles, URLs, usernames, tags, notes, and secrets stay inside that encrypted database.

**Test version: don't store real passwords.** The banner stays on until an independent Phase 5 security review.

## Reporting and release requirements

These three requirements are recorded here and in `SECURITY_REVIEW_PACK.md`.

1. Exact VM OS + honest Windows-only feature test matrix:
   - Run a shell command to capture and report the EXACT Windows OS edition and build number this VM is running (e.g. via `Get-CimInstance Win32_OperatingSystem | Select-Object Caption, Version, BuildNumber`).
   - Include a clear status table for EVERY Windows-only feature:
     * DPAPI Secret Key protection (`CryptProtectData` / `CryptUnprotectData`)
     * Windows Hello unlock
     * Screenshot blocking (`WDA_EXCLUDEFROMCAPTURE`)
     * Clipboard clearing & Windows Clipboard History exclusion
     * System sleep / workstation lock auto-lock
   - For EACH feature, state honestly whether it was **Tested live on real Windows** (with exact proof/test output) or **NOT tested live on real Windows** (e.g., compile-checked only / mocked / headless VM lacks biometric hardware or sleep trigger). NEVER mark any feature as "Done" if it was not actually tested on real Windows — mark untested ones plainly as "Implemented / Pending live test on real PC".

2. Source code, reproducible build steps, and installer SHA-256 checksum:
   - Ensure the full source code is committed cleanly in the repository, with exact step-by-step commands in `README.md` to build the Windows `.msi`/`.exe` installer from source.
   - Compute and report the exact `SHA-256` checksum (via `Get-FileHash -Algorithm SHA256`) for every generated Windows installer/binary artifact.

3. Made-up data only:
   - Confirm in your final report that strictly made-up test passwords/data were used everywhere in tests and screenshots (zero real credentials).

## Exact VM OS used for this build

Command:

```powershell
Get-CimInstance Win32_OperatingSystem | Select-Object Caption, Version, BuildNumber
```

Output captured on this VM:

```
Caption        : Microsoft Windows Server 2022 Datacenter
Version        : 10.0.20348
BuildNumber    : 20348
```

This VM is **Windows Server 2022 Datacenter, build 20348**. It is real Windows. It is not Windows 10 Home and not Windows 11. Windows 10-only and Windows 11-only live behavior still needs a check on those PCs.

## Windows-only feature test matrix

| Feature | Status | Live proof or reason |
| --- | --- | --- |
| DPAPI Secret Key protection (`CryptProtectData` / `CryptUnprotectData`) | **Tested live on real Windows** | `cargo test --locked --test windows_live -- --nocapture --test-threads=1` printed `LIVE_DPAPI protect_bytes=246 unprotect_ok=true`. The blob did not contain the made-up Secret Key. Unit test `hello::tests::dpapi_blob_does_not_contain_plaintext_secret` also passed. |
| Windows Hello unlock | **Implemented / Pending live test on real PC** | Live probe printed `LIVE_HELLO available=false`. This VM has no biometric hardware, and Hello unlock was not exercised. |
| Screenshot blocking (`WDA_EXCLUDEFROMCAPTURE`) | **Tested live on real Windows** | With the release `strongbox.exe` running and `STRONGBOX_ALLOW_CAPTURE` unset: `HWND=1311018 GetWindowDisplayAffinity_ok=True affinity=0x11` and `WDA_EXCLUDEFROMCAPTURE_ACTIVE`. |
| Clipboard clearing & Windows Clipboard History exclusion | **Tested live on real Windows** for copy, history-exclusion formats, and hash-compare clear | Live test printed `LIVE_CLIPBOARD copied_and_cleared=true` and asserted `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory`, and `CanUploadToCloudClipboard` were present. Clipboard wipe caused by an actual workstation lock was **not** triggered on this VM. |
| System sleep / workstation lock auto-lock | **Implemented / Pending live test on real PC** | Live probe printed `LIVE_WORKSTATION_LOCKED_NOW=false`. Sleep and workstation lock were not triggered on this VM. |

## What v1 does

- Master Password plus a randomly generated Secret Key (`A3-XXXXXX-XXXXXX-…`)
- Argon2id derives a Key Encryption Key (KEK) from Master Password + Secret Key + salt (64 MiB, 3 iterations for new vaults)
- The KEK wraps a random 256-bit Data Encryption Key (DEK) with AES-256-GCM
- SQLCipher uses the DEK to encrypt the whole vault file
- `vault.header` stores the vault format version, Argon2id parameters, salt, wrapped DEK, and Hello policy timestamps. It does not store item secrets
- Changing the Master Password re-wraps the DEK with a new KEK, fresh salt, and current Argon2id parameters. **Change the vault key too** creates a new DEK and re-encrypts the vault so an old backup plus the old password cannot open the current vault
- Weak Master Passwords are refused on create and change using the zxcvbn estimator. A live strength meter and a 6-word EFF diceware generator are shown
- Local vault in `%LocalAppData%\StrongboxData` (override with `STRONGBOX_DATA_DIR`). The program folder `%LocalAppData%\Strongbox` is separate, so deleting the program files by hand cannot remove the vault. On first launch, an existing vault and backups in the old program folder are copied into `StrongboxData`, checked, and only then removed from the old folder.
- Secret Key stored with Windows DPAPI, never as plaintext beside `vault.db`
- Emergency Kit is shown at setup. Strongbox writes one printable PDF only when you choose a save location, warns about cloud-synced folders, and lets you view or delete the kit later from Settings after re-entering the Master Password
- Auto-lock after 5 minutes of inactivity, plus a Lock button. Sleep and workstation-lock detection are implemented and still need a live test on a real PC
- Optional Windows Hello unlock using a DPAPI-wrapped DEK. Hello only confirms it is you. Master Password is required after a Windows restart and at least every 14 days
- Secrets are copied from Rust, not from React, except when you click **Edit**, which loads the full item into the editor. The clipboard clears after 30 seconds only if it still holds that secret, and secrets are excluded from Windows Clipboard History and Cloud Clipboard
- Daily encrypted backups, a second backup location, keep-last-14, decrypt-verify after write, and a warning when the newest backup is older than 3 days or a drive is missing
- After a Master Password change, Strongbox warns that old backups still open with the **old** password and offers a fresh backup plus deletion of the old ones
- Encrypted vault export, and a plain CSV export that warns first
- Three-pane vault UI, Quick Search (`Ctrl+Shift+Space` globally, configurable; `Ctrl+K` in the app), password/passphrase generator, and Watchtower
- TOTP codes are **off by default**
- CSV import from Google/Chrome, Apple/iPhone Passwords, Microsoft Edge, 1Password, and Strongbox CSV, with preview, duplicate handling, and a warning plus delete action for the plaintext CSV
- Windows 11 visuals stay off on Windows 10 and on this Server build. Screenshot blocking uses `WDA_EXCLUDEFROMCAPTURE` on build 19041 and later, with a `WDA_MONITOR` fallback on older builds

Cloud sync and shared vaults are intentionally out of scope for v1.

## Threat model, honestly

A stolen laptop is the main case Strongbox is designed around:

- Windows login
- DPAPI protection of the Secret Key
- Your Master Password and Secret Key
- SQLCipher encryption of the vault file

BitLocker is helpful if you already use it. Strongbox does **not** require BitLocker and does **not** claim that BitLocker is present.

Strongbox does **not** claim to survive malware already running as you, a keylogger, or a copied vault plus a stolen Master Password and Secret Key. If both the Master Password and Secret Key are lost, the vault cannot be recovered.

TOTP seeds stored in the same vault help if a website password is stolen. They do not help if someone has already unlocked Strongbox.

CSV import files remain plaintext on disk until you delete them. Deleting a file on an SSD does not guarantee forensic erasure.

## For the person using Strongbox

1. Install the Windows build (`.msi` or NSIS `.exe`), or build from source as described below.
2. Create a Master Password. Strongbox shows a Secret Key once.
3. Save or print the Emergency Kit as one PDF in a folder you choose. Store it offline, not in OneDrive, Dropbox, Google Drive, or synced Documents. The kit has a blank line for a handwritten Master Password hint — do not write the password itself. After printing, delete the saved file from Settings if you do not want a plaintext copy on disk.
4. Add items with **New Item**, load the sample items in an empty vault, or use **Import** and review the preview before committing.
5. Use **Lock** when you step away. After unlock, copied passwords clear from the clipboard automatically.

If you restore onto a new folder or PC, you need the Secret Key from the Emergency Kit **and** the Master Password. The original PC's DPAPI blob is not enough.

Until the test banner is removed, do not store real passwords in Strongbox.

## Update Strongbox

1. Back up your vault. Use **Create primary backup** or **Save backup as…**, and keep the Secret Key from the Emergency Kit.
2. Install the new version over the old one, or replace the portable program files. Do not delete the vault data folder.
3. Open Strongbox, unlock with your Master Password, and check that your items are there.

## Build the Windows installer from source

These commands were used on this VM. Run them in **PowerShell** from a clean checkout of this repository.

### 1. Install the toolchain

- Windows 10 build 19045 or later, or Windows 11. This build was produced on Windows Server 2022 build 20348.
- [Node.js 22+](https://nodejs.org/) — this build used Node `v22.24.0` and npm `10.9.9`
- [Rust stable](https://rustup.rs/) with the MSVC toolchain — this build used `rustc 1.100.1` and `cargo 1.100.1`
- Visual Studio Build Tools with the C++ workload
- Microsoft Edge WebView2 Runtime
- [Strawberry Perl](https://strawberryperl.com/) — this build used `C:\Strawberry\perl\bin\perl.exe`
- NASM — this build used `C:\Users\Docker\AppData\Local\bin\NASM\nasm.exe`
- NSIS and WiX are downloaded by the Tauri CLI during `npm run tauri build` if they are missing

### 2. Open the repository

```powershell
cd C:\path\to\strongbox
```

### 3. Put Perl and NASM on PATH for this shell

Adjust the paths if your install locations differ:

```powershell
$env:PATH = "C:\Strawberry\perl\bin;C:\Strawberry\c\bin;C:\Users\Docker\AppData\Local\bin\NASM;" + $env:PATH
$env:PERL = "C:\Strawberry\perl\bin\perl.exe"
```

### 4. Install frontend dependencies

```powershell
npm ci
```

### 5. Typecheck and build the UI

```powershell
npm run build
```

### 6. Run the Rust tests

```powershell
cd src-tauri
cargo test --locked -- --test-threads=1
cd ..
```

### 7. Build the portable binary and both installers

```powershell
npm run tauri build
```

### 8. Confirm the artifacts

```powershell
Get-FileHash -Algorithm SHA256 -Path @(
  "src-tauri\target\release\strongbox.exe",
  "src-tauri\target\release\bundle\nsis\Strongbox_0.1.0_x64-setup.exe",
  "src-tauri\target\release\bundle\msi\Strongbox_0.1.0_x64_en-US.msi"
)
```

Typical artifact paths:

- `src-tauri\target\release\strongbox.exe`
- `src-tauri\target\release\bundle\nsis\Strongbox_0.1.0_x64-setup.exe`
- `src-tauri\target\release\bundle\msi\Strongbox_0.1.0_x64_en-US.msi`

Tauri patches `strongbox.exe` with bundle type information while producing the installers. Use the hash of the `.exe` **after** `Finished 2 bundles`, not a hash taken before the installer step.

The GitHub Actions workflow in `.github/workflows/build-windows.yml` installs Perl and NASM, runs `npm audit`, `cargo audit`, `cargo test --locked`, and `npm run tauri build` on `windows-latest`.

## SHA-256 checksums from this build

Computed with `Get-FileHash -Algorithm SHA256` after the final `npm run tauri build` on this VM. A rebuild on another machine will produce different hashes.

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| `src-tauri\target\release\strongbox.exe` | 11503616 | `65D125A4B554C67E15662CD410EA958BC59AAD0B8CC3736A5F71F526564C5396` |
| `src-tauri\target\release\bundle\nsis\Strongbox_0.1.0_x64-setup.exe` | 3721777 | `A317520C3DB61083F4D2DFCADFED95D61F2B50C8DFC04BA5E53107DB5754F6A4` |
| `src-tauri\target\release\bundle\msi\Strongbox_0.1.0_x64_en-US.msi` | 5046272 | `6F3EEFC2D7F4AC80CE4CDACF15CBA1FC59F97833F4A20D36C84D3893CB0DF686` |

The installers and `strongbox.exe` are build outputs. They are not committed. Rebuild from the committed source and compare hashes only against a build made with the same toolchain.

## Develop

```powershell
npm ci
$env:STRONGBOX_DATA_DIR = "$env:TEMP\strongbox-dev"
npm run tauri dev
```

`STRONGBOX_DATA_DIR` keeps test data out of `%LocalAppData%\StrongboxData`.

Screenshot blocking makes ordinary screen capture of the window black. For local screenshots only:

```powershell
$env:STRONGBOX_ALLOW_CAPTURE = "1"
```

Do not leave that variable set for normal use.

## Tests

```powershell
cd src-tauri
cargo test --locked -- --test-threads=1 --nocapture
```

They check:

- Argon2id + AES-256-GCM round-trip
- Rejection of a wrong Master Password, wrong Secret Key, and a tampered SQLCipher database
- The raw SQLCipher file, header, journal, and WAL/SHM sidecars contain none of the test titles, URLs, usernames, tags, passwords, card numbers, API keys, or notes
- After a Master Password change, the old password is rejected, the new password unlocks, and items remain intact
- Interrupted Master Password rotation recovers to a usable header
- Restore onto a fresh folder requires the Secret Key because the DPAPI blob is not copied
- Item detail sent to the UI does not include secret values
- Windows Hello requires the Master Password after a reboot or 14 days
- TOTP codes match RFC 6238 test vectors
- Chrome, Apple, Edge, and 1Password CSV parsers, including Apple `OTPAuth` URIs
- Backup and restore from a fresh directory using Secret Key + Master Password
- Weak Master Passwords are refused
- TOTP is disabled by default
- Encrypted export and CSV export round-trip every field
- Backups are verified by decrypting after write
- SQLite temp files stay off disk during open, query, and import
- Live Windows probes for OS build, DPAPI, Hello availability, clipboard clear, and workstation-lock state

Frontend checks:

```powershell
npm run typecheck
npm run build
```

Audits:

```powershell
npm audit
cd src-tauri
cargo audit
```

## Results from this VM

- `cargo test --locked -- --test-threads=1 --nocapture`: 19 lib tests passed, 22 security tests passed, 5 live Windows tests passed. Exit code 0.
- `npm audit`: `found 0 vulnerabilities`
- `cargo audit`: scanned 473 crate dependencies, exit code 0, no advisories reported
- `npm run build`: `tsc --noEmit` and Vite 6.4.6 succeeded
- `npm run tauri build`: produced the NSIS `.exe` and `.msi` listed above

## Made-up data only

Strictly made-up test passwords and data were used everywhere in tests and screenshots. Zero real credentials were used.

Examples of the made-up values:

- Master Password used to unlock the screenshot vault: `MasterPassword-TEST`
- Demo logins such as GitHub / `octocat` / `Tr0ub4dor&3-demo`
- Sample import rows such as `figma-demo-pass-42`
- Disk-scan test secrets such as `UNIQUE_TEST_PASSWORD_9f3a`
- Clipboard live test string: `made-up-clipboard-secret-42`
- DPAPI live test string: `A3-TESTSECRETKEYVALUE0000000001`

Screenshots of the running app were taken with that made-up demo vault. Passwords stayed masked. Reveal was not used.

## Security notes

- Cryptography uses the `argon2` and `aes-gcm` crates plus SQLCipher. Strongbox does not implement its own cipher.
- Hierarchy: Master Password + Secret Key → Argon2id KEK → AES-256-GCM wrapped DEK → SQLCipher vault file.
- Journal mode is DELETE with `secure_delete`. `SQLITE_TEMP_STORE=3` and `PRAGMA temp_store = MEMORY` keep SQLite temp files in RAM.
- The Secret Key is stored for same-PC unlock with Windows DPAPI, not as plaintext in SQLite or beside the vault.
- Windows Hello only confirms the user. The DEK is DPAPI-wrapped; a PIN or biometric is never used as an encryption key.
- Locking the vault drops the in-memory DEK. Item secrets use self-wiping `SecretText` buffers, Master Password and Secret Key command inputs use `Zeroizing<String>`, and Windows `VirtualLock` is applied to key material where the OS allows it. SQLCipher still decrypts database pages in its own memory while the vault is open.
- Saving or listing items rebuilds summaries from titles, usernames, URLs, and tags only. Full item secrets are decrypted when you reveal, copy, edit, export, or run Watchtower.
- The UI receives item summaries and a detail view without password, card, API, or license secret values. Reveal and copy of those fields happen in Rust. **Edit** loads the full item, including secrets, into React. Notes are included in the detail view.
- Search uses in-memory summaries only.
- The main window asks Windows to exclude it from screen capture, except when `STRONGBOX_ALLOW_CAPTURE=1` is set for local screenshots.
- Dependency versions are pinned. `npm audit` and `cargo audit` run in CI.
- v1 is single-user and offline. Treat the Emergency Kit like a spare house key, and keep it offline and away from the vault folder.

See `SECURITY_REVIEW_PACK.md` for the secret inventory, the honest Windows test matrix, and the Findings & Fixes log.

## Project layout

- `src/` — React + TypeScript UI
- `src-tauri/` — Rust vault, SQLCipher, import, backups, Windows clipboard/Hello
- `src-tauri/tests/security.rs` — integration tests
- `src-tauri/tests/windows_live.rs` — live Windows API probes using made-up strings
- `scripts/probe-windows-features.ps1` — OS and `WDA_EXCLUDEFROMCAPTURE` probe
- `SECURITY_REVIEW_PACK.md` — architecture, secret inventory, test evidence, findings log
