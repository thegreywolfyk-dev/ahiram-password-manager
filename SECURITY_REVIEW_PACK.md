# Strongbox security review pack

This pack is for an independent reviewer. It describes what Strongbox v1 does, where secrets move, what was tested, and what was not. The persistent banner **Test version: don't store real passwords** stays on until a Phase 5 independent review passes (`src-tauri/src/config.rs`, `TEST_VERSION_BANNER = true`).

## Reporting and release requirements

These three requirements are recorded here and in `README.md`.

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

## Exact VM OS

Command run on this VM:

```powershell
Get-CimInstance Win32_OperatingSystem | Select-Object Caption, Version, BuildNumber
```

Output:

```
Caption        : Microsoft Windows Server 2022 Datacenter
Version        : 10.0.20348
BuildNumber    : 20348
```

Also observed: `OSArchitecture` 64-bit, `ProductType` 3. This is real Windows. It is not Windows 10 Home build 19045 and not Windows 11. Results below apply to this Server 2022 build unless a row says otherwise.

## Windows-only feature test matrix

| Feature | Status | Evidence |
| --- | --- | --- |
| DPAPI Secret Key protection (`CryptProtectData` / `CryptUnprotectData`) | **Tested live on real Windows** | Live test `live_dpapi_protect_unprotect_round_trip` printed `LIVE_DPAPI protect_bytes=246 unprotect_ok=true` and asserted the DPAPI blob did not contain the made-up plaintext `A3-TESTSECRETKEYVALUE0000000001`. Unit test `dpapi_blob_does_not_contain_plaintext_secret` also passed on this VM. |
| Windows Hello unlock | **Implemented / Pending live test on real PC** | **NOT tested live on real Windows** as an unlock. Live probe `live_windows_hello_availability_probe` printed `LIVE_HELLO available=false`. This headless VM has no biometric hardware. `UserConsentVerifier` availability was queried and did not panic. Hello unlock, the 14-day policy, and the reboot policy were exercised only as Rust policy tests (`hello_requires_master_password_after_reboot_or_fourteen_days`), not with a real Hello prompt. |
| Screenshot blocking (`WDA_EXCLUDEFROMCAPTURE`) | **Tested live on real Windows** | Release window, capture allowed unset: `HWND=1311018 GetWindowDisplayAffinity_ok=True affinity=0x11` and `WDA_EXCLUDEFROMCAPTURE_ACTIVE`. `0x11` is `WDA_EXCLUDEFROMCAPTURE`. With `STRONGBOX_ALLOW_CAPTURE=1`, the same probe reported `affinity=0x0` and `CAPTURE_EXCLUSION_NOT_ACTIVE`, which is the screenshot-only override. |
| Clipboard clearing & Windows Clipboard History exclusion | **Tested live on real Windows** for copy, exclusion formats, and hash-compare clear | Live test printed `LIVE_CLIPBOARD copied_and_cleared=true`. The test copied the made-up string `made-up-clipboard-secret-42`, asserted the three history-exclusion clipboard formats were present, then cleared the clipboard because the hash still matched. Clearing the clipboard because the workstation locked was **not** live-tested: the lock probe printed `LIVE_WORKSTATION_LOCKED_NOW=false`. |
| System sleep / workstation lock auto-lock | **Implemented / Pending live test on real PC** | **NOT tested live on real Windows** as a sleep or lock event. Code is in `src-tauri/src/session.rs` and `spawn_autolock` in `src-tauri/src/commands.rs`. The live probe only recorded that the workstation was unlocked. Sleep was not triggered. Idle auto-lock after 5 minutes was not timed on this VM during the screenshot session. |

No row above is marked Done. Untested Windows behavior is marked **Implemented / Pending live test on real PC**.

## Architecture

Strongbox is a single-user offline desktop app.

- UI: React + TypeScript in `src/`, built by Vite, hosted in a Tauri 2 WebView.
- Backend: Rust in `src-tauri/src/`. Tauri commands in `commands.rs` are the only UI entry points (`lib.rs`).
- Crypto: `argon2` Argon2id and `aes-gcm` AES-256-GCM in `crypto.rs`. No custom cipher.
- Vault file: SQLCipher via `rusqlite` `bundled-sqlcipher-vendored-openssl` in `db.rs`.
- Header: unencrypted `vault.header` in `header.rs` holds format version, KDF parameters, salt, wrapped DEK, and verifier. It does not hold item secrets.
- Local files: `%LocalAppData%\StrongboxData`, or `STRONGBOX_DATA_DIR`. The installer program folder remains `%LocalAppData%\Strongbox`.

Key hierarchy:

1. User chooses a Master Password. Strongbox generates a Secret Key.
2. Argon2id derives a KEK from Master Password + Secret Key + salt.
3. A random 256-bit DEK is wrapped with AES-256-GCM under the KEK.
4. SQLCipher opens `vault.db` with the DEK.
5. On this PC, the Secret Key is stored as a DPAPI blob in `secret_key.dpapi`.
6. Optional Hello stores a DPAPI-wrapped DEK in `hello_dek.dpapi`. Hello is an identity check, not a key.

Lock drops the DEK, clears in-memory summaries, zeroizes pending import payloads, and clears the clipboard only if it still holds the last copied secret.

### Source map

| Path | Role |
| --- | --- |
| `src-tauri/src/crypto.rs` | Secret Key, Argon2id, AES-256-GCM, DEK wrap/unwrap, verifier |
| `src-tauri/src/header.rs` | `vault.header`, format version, atomic write/recover |
| `src-tauri/src/db.rs` | SQLCipher open, memory temp store, integrity check |
| `src-tauri/src/vault.rs` | Create, unlock, lock, items, import, export, backups, password change |
| `src-tauri/src/hello.rs` | DPAPI and Windows Hello |
| `src-tauri/src/clipboard.rs` | Clipboard copy, hash compare, history exclusion |
| `src-tauri/src/memprotect.rs` | `VirtualLock` around the DEK |
| `src-tauri/src/session.rs` | Workstation lock and sleep-gap detection |
| `src-tauri/src/commands.rs` | Tauri commands, autolock thread, capture exclusion |
| `src-tauri/src/backup.rs` | Encrypted backups, retention, health |
| `src-tauri/src/export.rs` | Encrypted archive `SBXEXP01` |
| `src-tauri/src/import.rs` | CSV parsers |
| `src-tauri/src/emergency_kit.rs` | Printable kit written only on request |
| `src-tauri/src/password_strength.rs` | Master Password refusal rules |
| `src-tauri/src/osinfo.rs` | Windows build and capture capability |
| `src-tauri/src/watchtower.rs` | Weak/short/reused analysis in Rust |
| `src/App.tsx`, `src/api.ts`, `src/demo.ts` | React UI and invoke bridge |
| `src-tauri/tests/security.rs` | Security integration tests |
| `src-tauri/tests/windows_live.rs` | Live Windows probes |

## Secret inventory

Every place a secret is held, passed, or copied is listed below. "Secret" here means Master Password, Secret Key, DEK, KEK, item passwords, card numbers, CVV, PIN, API secrets, license keys, TOTP seeds, and notes that may contain secrets.

### Rust — held

| Location | What is held | Lifetime |
| --- | --- | --- |
| `crypto.rs` `VaultKey`, `SecretBytes` | DEK and secret byte buffers | Zeroized on drop |
| `models.rs` `SecretText` | Item passwords, notes, TOTP seeds, card numbers, CVV, PIN, API secrets, license keys | Zeroized on drop |
| `commands.rs` Master Password / Secret Key inputs | Unlock, create, change-password, restore, and Emergency Kit re-auth strings | Wrapped in `Zeroizing<String>` for the command call |
| `crypto.rs` `derive_kek` | KEK bytes | Caller-owned; used to wrap/unwrap the DEK |
| `memprotect.rs` `LockedDek` | DEK, with `VirtualLock` when Windows allows | Drop unlocks and zeroizes |
| `vault.rs` `VaultService.dek` | Unlocked DEK | Dropped on lock |
| `vault.rs` `VaultService.summaries` | Titles, usernames, URLs, tags. No passwords | Cleared on lock. Rebuilt without decrypting full item secrets |
| `vault.rs` `pending_imports` | Full parsed CSV items, including passwords | Zeroized and cleared on lock or commit |
| `db.rs` `open_encrypted` | Hex encoding of the DEK in a local `String` passed to `PRAGMA key` | Zeroized after the open call. SQLCipher still holds the key while the connection is open |
| `hello.rs` | DPAPI plaintext during protect/unprotect of Secret Key or DEK | Returned to caller |
| `clipboard.rs` `LAST_SECRET_HASH` | SHA-256 of the last copied secret, not the secret itself | Zeroized after clear |
| `clipboard.rs` Windows clipboard | The copied secret text, plus history-exclusion formats | Cleared after the timeout if the hash still matches, and on lock if unchanged |
| `import.rs` `ParsedImport` | CSV passwords in memory | Held until preview commit or lock |
| `watchtower.rs` | Item passwords while scoring | Function scope; report returns summaries only |
| `commands.rs` `demo_items` | Made-up sample passwords compiled into the binary | Written into the vault only when the user loads samples into an empty vault |
| `emergency_kit.rs` | Secret Key while writing PDF/HTML | Only when the user asks to save the kit |

### Rust — passed or copied

| Location | Direction | Secret |
| --- | --- | --- |
| `commands.rs` `create_vault` | React → Rust, then Rust → React | Master Password in; Secret Key out in `CreateVaultResult` |
| `commands.rs` `unlock_vault` | React → Rust | Master Password and optional Secret Key |
| `commands.rs` `change_master_password` | React → Rust | Current and new Master Password, optional Secret Key |
| `commands.rs` `import_encrypted_archive` | React → Rust | Master Password and Secret Key |
| `commands.rs` `save_emergency_kit` | React → Rust | Secret Key |
| `commands.rs` `reveal_secret` | Rust → React | One requested secret field |
| `commands.rs` `get_item_for_edit` | Rust → React | Full `VaultItem`, including every secret field |
| `commands.rs` `save_item` | React → Rust | Full `VaultItem` from the editor |
| `commands.rs` `generate_secret` / `generate_diceware` | Rust → React | Newly generated password or passphrase |
| `commands.rs` `copy_generated_secret` | React → Rust → clipboard | Generated secret |
| `commands.rs` `copy_secret_to_clipboard` | Rust → clipboard | Secret field, without sending it to React |
| `commands.rs` `password_strength` | React → Rust | Master Password candidate being typed |
| `commands.rs` `totp_code` | Rust → React | Current TOTP code, only if TOTP is enabled |
| `commands.rs` `preview_import` | Disk → Rust | Plaintext CSV contents |
| `commands.rs` `export_plaintext_csv` | Rust → disk | Every item field, including passwords, after a user warning |
| `commands.rs` `export_encrypted` | Rust → disk | Encrypted header + SQLCipher file |
| `vault.rs` `unlock` | DPAPI file → memory | Secret Key, when the caller does not supply one |
| `backup.rs` | Vault files → backup folder | Encrypted `vault.db` and `vault.header` copies |
| `paths.rs` | Disk | `secret_key.dpapi`, `hello_dek.dpapi`. Emergency Kit is stored outside the vault folder |

`get_item_detail` returns `ItemDetailView`. That view includes title, username, URL, notes, tags, cardholder, and expiry, plus boolean `has_*` flags. It does not include password, card number, CVV, PIN, API key, API secret, license key, or TOTP seed. Notes are included and can contain secrets.

Search (`list_items`) uses summaries only.

### React — held, passed, or copied

| Location | What happens |
| --- | --- |
| `src/App.tsx` setup form | Master Password and confirmation live in React state until create returns |
| `src/App.tsx` `created.secret_key` | Secret Key is displayed once after vault creation and passed back to `saveEmergencyKit` |
| `src/App.tsx` unlock form | Master Password, and Secret Key if the DPAPI blob is missing, live in React state until unlock |
| `src/App.tsx` `revealed` | After the user clicks Reveal, that one field's plaintext lives in React state until hidden or the item changes |
| `src/App.tsx` editor `draft` | **Edit** calls `getItemForEdit` and holds the full item, including secrets, in React until save or cancel |
| `src/App.tsx` generator | Generated secret lives in React state and can be copied through `copyGenerated` |
| `src/App.tsx` password change form | Current password, new password, and confirmation live in React state |
| `src/App.tsx` strength meter | Master Password candidate is sent to Rust `password_strength` |
| `src/api.ts` | Invoke bridge for every command above. It does not persist secrets |
| `src/demo.ts` | Browser-only `?demo` preview holds made-up passwords in memory. The desktop app does not use this path when Tauri is present |
| `src/types.ts` | `VaultItem` type includes secret fields because Edit and Save need them |

React does not receive item passwords for the normal detail pane. Copy of a stored password calls Rust, which writes the clipboard.

### Disk

| File | Contents |
| --- | --- |
| `vault.db` | SQLCipher-encrypted items and settings |
| `vault.header` | Salt, KDF params, wrapped DEK, verifier. No item secrets |
| `secret_key.dpapi` | DPAPI blob of the Secret Key |
| `hello_dek.dpapi` | DPAPI blob of the DEK, only if Hello unlock was enabled |
| `settings.json` | Non-secret settings |
| backups | Copies of the encrypted database and header |
| Emergency Kit PDF/HTML | Secret Key in plaintext, only after the user asks, stored outside the vault folder |
| Import CSV / plain export CSV | Plaintext passwords until the user deletes the file |

## Honest limits

- This review pack is not an independent audit.
- Malware running as the signed-in user can read the unlocked vault.
- `get_item_for_edit` sends secrets to React. Reveal also sends one field to React.
- SQLCipher keeps the vault key in its own memory while a connection is open. Strongbox zeroizes the temporary hex string after `PRAGMA key`, but it cannot wipe SQLCipher's internal buffers.
- Hello unlock was not proven on this VM.
- Sleep and workstation-lock auto-lock were not proven on this VM.
- Deleting a plaintext CSV on an SSD does not guarantee forensic erasure.
- TOTP in the same vault does not protect against someone who already unlocked Strongbox.
- BitLocker is not required and was not part of this VM test. A TPM query on this VM returned access denied.

## Test and audit results

All tests used made-up values only.

### `cargo test --locked -- --test-threads=1 --nocapture`

Exit code 0.

```
running 19 tests
...
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

running 22 tests
...
test tampered_sqlcipher_database_fails_to_unlock ... hmac check failed for pgno=1
ok
test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

running 5 tests
test live_clipboard_copy_and_hash_clear ... LIVE_CLIPBOARD copied_and_cleared=true
ok
test live_dpapi_protect_unprotect_round_trip ... LIVE_DPAPI protect_bytes=246 unprotect_ok=true
ok
test live_windows_hello_availability_probe ... LIVE_HELLO available=false
ok
test live_windows_os_build_is_reported ... LIVE_OS name=Windows 10 or Server (build 20348) build=20348 win11=false capture_supported=true
ok
test live_workstation_lock_probe_does_not_lock_the_pc ... LIVE_WORKSTATION_LOCKED_NOW=false
ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The SQLCipher `hmac check failed for pgno=1` lines are the expected failure from the tamper test. The test itself passed.

Security tests included: crypto round-trip, no plaintext on disk, wrong password, tampered database, RFC 6238, CSV parsers, backup restore, cross-PC restore without DPAPI, lock, password change, interrupted rotation, Emergency Kit not written until requested, detail view without secrets, Hello reboot/14-day policy, CSV delete, weak Master Password refusal, TOTP off by default, encrypted and CSV export round-trips, backup decrypt-verify, and SQLite temp files staying off disk.

### `npm audit`

```
found 0 vulnerabilities
```

### `cargo audit`

```
Loaded 1667 security advisories
Scanning Cargo.lock for vulnerabilities (473 crate dependencies)
```

Exit code 0. No advisories were reported.

### Frontend and installer build

- `npm run build`: `tsc --noEmit` and Vite 6.4.6 succeeded
- `npm run tauri build`: NSIS and MSI bundles finished

### Capture-exclusion probe

Without `STRONGBOX_ALLOW_CAPTURE`:

```
HWND=1311018 GetWindowDisplayAffinity_ok=True affinity=0x11
WDA_EXCLUDEFROMCAPTURE_ACTIVE
```

With `STRONGBOX_ALLOW_CAPTURE=1`, used only so screenshots could be taken:

```
affinity=0x0
CAPTURE_EXCLUSION_NOT_ACTIVE
```

## Installer SHA-256

From `Get-FileHash -Algorithm SHA256` after the final build on this VM:

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| `src-tauri\target\release\strongbox.exe` | 11503616 | `65D125A4B554C67E15662CD410EA958BC59AAD0B8CC3736A5F71F526564C5396` |
| `src-tauri\target\release\bundle\nsis\Strongbox_0.1.0_x64-setup.exe` | 3721777 | `A317520C3DB61083F4D2DFCADFED95D61F2B50C8DFC04BA5E53107DB5754F6A4` |
| `src-tauri\target\release\bundle\msi\Strongbox_0.1.0_x64_en-US.msi` | 5046272 | `6F3EEFC2D7F4AC80CE4CDACF15CBA1FC59F97833F4A20D36C84D3893CB0DF686` |

Build steps are in `README.md`.

## Made-up data only

Strictly made-up test passwords and data were used everywhere in tests and screenshots. Zero real credentials were used.

The screenshot vault was unlocked with `MasterPassword-TEST`. Sample items included GitHub / octocat, Fastmail, Northshore Bank, Office Wi-Fi, Shared Lab, a Visa test number `4111111111111111`, and `AKIADEMOKEYEXAMPLE`. The sample import CSV used `imported-github-pass`, `figma-demo-pass-42`, `notion-demo-pass-19`, and `linear-demo-pass-77`. Passwords in the screenshots stayed masked.

## Findings & Fixes

Use this table for review findings. Status is one of: Open, Fixed, Accepted risk, Needs live PC test.

| ID | Finding | Severity | Status | Fix or evidence | Reviewer notes |
| --- | --- | --- | --- | --- | --- |
| F-01 | `vite` 5.4.21 had GHSA-p4f5-76q4-ffq7; `esbuild` had a moderate advisory | High | Fixed | Upgraded to pinned `vite` 6.4.6. `npm audit` now reports 0 vulnerabilities | |
| F-02 | `libsqlite3-sys` 0.30.1 / RUSTSEC-2026-0459 | High | Fixed | Upgraded `rusqlite` to 0.44.0 with SQLCipher 4.21.0. `cargo audit` reports no findings | |
| F-03 | `chrono` was unmaintained | Low | Fixed | Removed `chrono`. Timestamps use a local formatter | |
| F-04 | Tampered SQLCipher file could open if only a middle byte was flipped | High | Fixed | Open now runs `PRAGMA cipher_integrity_check`. Tamper test fails closed | |
| F-05 | Windows Hello unlock has not been proven with real Hello hardware | Medium | Needs live PC test | Implementation is present. This VM printed `LIVE_HELLO available=false` | |
| F-06 | Sleep and workstation-lock auto-lock have not been proven by triggering sleep or lock | Medium | Needs live PC test | Probe printed `LIVE_WORKSTATION_LOCKED_NOW=false` | |
| F-07 | This build VM is Windows Server 2022 build 20348, not Windows 10 Home or Windows 11 | Medium | Needs live PC test | OS command output is recorded above | |
| F-08 | **Edit** sends the full item, including secrets, to React | Medium | Open | `get_item_for_edit` returns `VaultItem`. Detail view and copy keep secrets in Rust | |
| F-09 | Item notes are included in the detail view sent to React | Low | Open | `ItemDetailView.notes` | |
| F-10 | SQLCipher key hex in `db.rs` is not zeroized after open | Low | Fixed | Temporary hex and pragma strings are zeroized after `PRAGMA key` / `PRAGMA rekey` | |
| F-11 | Clipboard wipe on an actual workstation lock was not live-tested | Low | Needs live PC test | Copy, history exclusion, and hash clear were live-tested | |
| F-12 | Import modal needs an inner scroll on a 1024×768 desktop to show Duplicate handling and the pinned buttons together | Low | Open | Footer buttons stay visible; preview content scrolls | |
| F-13 | | | | | |
| F-14 | | | | | |

Reviewer sign-off:

| Role | Name | Date | Result |
| --- | --- | --- | --- |
| Independent reviewer | | | |
| Product owner | | | |
