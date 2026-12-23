# Strongbox

A password manager for Windows that keeps everything on your own PC. No account, no cloud, no tracking.

> [!WARNING]
> **Test version. Don't store real passwords in it.** No outside security professional has checked it.
> For real passwords today, use an established manager such as Bitwarden.

![The AI assistants page of Strongbox, with made-up data](docs/ai-assistants.png)

## What it does

- **Keeps** logins, payment cards, API keys, secure notes and backup codes in one encrypted file
- **Sorts** logins into groups by itself, and lets you make your own
- **Fills** logins and cards in Chrome, only on the site they were saved for
- **Makes** strong passwords and passphrases, and **Watchtower** points out weak and reused ones
- **Lets an AI assistant sign in for you** without ever seeing the password. You approve each time
- **Backs up** every day, encrypted, to one or two folders
- **Imports** from Chrome, Edge, Apple Passwords and 1Password

It opens with your Master Password and a Secret Key made on your PC. **If you lose both, nobody can open the vault.**

## Install

There is no signed download yet, so [build it yourself](#build-it-yourself). It needs Windows 10 (build 19045 or later) or Windows 11.

1. Run the installer you built and make a Master Password.
2. Save the Emergency Kit, print it, and keep it away from the PC. It holds your Secret Key.
3. Add items yourself, or press **Import**.

To update, make a backup first, then install the new version over the old one.

### Chrome

1. Open `chrome://extensions` and turn on **Developer mode**.
2. Press **Load unpacked** and choose the `extension` folder inside the Strongbox program folder.
3. In Strongbox, open **Settings**, press **Connect Chrome**, and type the code into the Strongbox button in Chrome.

### AI assistants

Strongbox speaks the [Model Context Protocol](https://modelcontextprotocol.io/), an open standard. It works with AI apps
on your PC that can start a local (stdio) MCP server. AI websites that only accept servers on the internet can't reach it.

Add this to the app's MCP settings, with the folder you installed to:

```json
{ "mcpServers": { "strongbox": { "command": "C:\\Strongbox\\strongbox.exe", "args": ["--mcp"] } } }
```

Then choose on Strongbox's **AI assistants** page what may be asked for. Everything there is off until you turn it on.
The assistant gets "done" or "no", never a username, password or card number. After a sign-in it can use that account
until you sign out, so allow only what you asked for.

## Security

- [How Strongbox protects your data, and what it can't protect against](docs/security-design.md)
- [Report a security problem privately](SECURITY.md)

## Build it yourself

You need [Node.js 22+](https://nodejs.org/), [Rust](https://rustup.rs/) with the MSVC toolchain, Visual Studio Build Tools
with C++, [Strawberry Perl](https://strawberryperl.com/) and [NASM](https://www.nasm.us/), with Perl and NASM on your `PATH`.

```powershell
git clone https://github.com/thegreywolfyk-dev/password-manager.git
cd password-manager
npm ci
npm run tauri build
```

The installers are then in `src-tauri\target\release\bundle`.

To try it with a throwaway vault instead:

```powershell
$env:STRONGBOX_DATA_DIR = "$env:TEMP\strongbox-dev"
npm run tauri dev
```

## Where things are

| Folder | What |
| --- | --- |
| `src/` | The screens, in React and TypeScript |
| `src-tauri/src/` | The vault, encryption, backups and Windows parts, in Rust |
| `src-tauri/tests/` | Tests |
| `extension/` | The Chrome extension |

[Changes](CHANGELOG.md) · [Helping](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md)

## Licence

Free for **personal, non-commercial use only**. You may read it, run it and change your own copy. You may not sell it,
use it for a business, or publish copies. The source is public, but this is not an open-source licence.
See [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
