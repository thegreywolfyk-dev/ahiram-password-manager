<p align="center"><img src="src-tauri/icons/128x128@2x.png" width="112" alt=""></p>

<h1 align="center">Ahiram Password Manager</h1>

<p align="center">
  A password manager for Windows that keeps everything on your own PC.<br>
  No account. No cloud. No tracking.
</p>

<p align="center">
  <a href="https://github.com/thegreywolfyk-dev/ahiram-password-manager/actions/workflows/build-windows.yml"><img src="https://github.com/thegreywolfyk-dev/ahiram-password-manager/actions/workflows/build-windows.yml/badge.svg?branch=main" alt="Build status"></a>
</p>

<h3 align="center"><a href="https://github.com/thegreywolfyk-dev/ahiram-password-manager/releases/latest">Download for Windows</a></h3>

<p align="center">
  <a href="#install">How to install</a> ·
  <a href="#install-with-an-ai-assistant">Install with an AI assistant</a> ·
  <a href="#ideas-and-questions">Suggest an idea</a> ·
  <a href="docs/security-design.md">Security</a> ·
  <a href="CHANGELOG.md">Changes</a>
</p>

> [!WARNING]
> No outside security professional has checked Ahiram yet. **Don't store real passwords in it.**
> For real passwords today, use an established manager such as Bitwarden.

![The list of saved items in Ahiram, with made-up data](docs/items.png)

## What it does

- **Opens** with your Master Password, or with your face, fingerprint or Windows PIN if you turn that on.
  A normal USB stick can be a key too: plug it in to open, pull it out to lock
- **Keeps** logins, payment cards, API keys, secure notes and backup codes in one encrypted file
- **Sorts** logins into groups by itself, and lets you make your own
- **Fills** logins and cards in Chrome, only on the site they were saved for
- **Makes** strong passwords and passphrases
- **Points out** weak, short and reused passwords in **Watchtower**
- **Lets an AI assistant ask to sign in for you.** Ahiram never tells it the password, and you approve each time
- **Backs up** every day, encrypted, to one or two folders
- **Imports** from Chrome, Edge, Apple Passwords and 1Password

The vault is locked with your Master Password and a Secret Key made on your PC. **If you lose both, nobody can open the vault.**

<details>
<summary>More pictures</summary>

**Watchtower**

![Watchtower showing weak, short and reused passwords, with made-up data](docs/watchtower.png)

**AI assistants**

![The AI assistants page, where you choose what may be asked for](docs/ai-assistants.png)

</details>

## Before you start

You need Windows 11, or Windows 10 build 19045 or later. Chrome is only needed for filling in websites.

There are two ways to install: [by yourself](#install), or [with an AI assistant](#install-with-an-ai-assistant).
Both end with [the first start](#first-start).

## Install

1. Open [the download page](https://github.com/thegreywolfyk-dev/ahiram-password-manager/releases/latest) and, under
   **Assets**, press the file that ends in `-setup.exe`. Download it only from there.
2. Check that you got the right file. Open PowerShell and run this, with the name of the file you downloaded:

   ```powershell
   Get-FileHash "$HOME\Downloads\Ahiram_0.5.0_x64-setup.exe"
   ```

   The long code must be the same as the SHA-256 on the download page. If it isn't, delete the file.
3. Open the file, press **Yes** when Windows asks for permission, and follow the installer.

Windows may say **"Windows protected your PC"**. That's because the installer isn't signed with a paid certificate yet.
If the code in step 2 matched, press **More info**, then **Run anyway**. If you'd rather not, that's a good reason to wait
for a signed version.

**Your copy is locked by default.** From version 0.3.0, Ahiram installs into Windows' protected `Program Files` folder, so other programs can't
swap or change it without a **Yes** from you. That's why Windows asks for permission, also for updates.

If you use the [GitHub CLI](https://cli.github.com/), you can also prove that GitHub built your file from this code
(also from version 0.3.0):

```powershell
gh attestation verify "$HOME\Downloads\Ahiram_0.5.0_x64-setup.exe" --repo thegreywolfyk-dev/ahiram-password-manager --source-ref refs/heads/main
```

## Install with an AI assistant

This works with an AI assistant that can run commands on your PC. Paste this into it:

```text
Help me install Ahiram Password Manager on this Windows PC, from
https://github.com/thegreywolfyk-dev/ahiram-password-manager

1. Read the README there first. Tell me that no security professional has checked it yet, and ask if I want
   to go on.
2. Find the newest release on that repository's Releases page. Tell me the file name and size, and wait
   for my yes before you download the file that ends in -setup.exe. Use no other website.
3. Compare the file's SHA-256 with the one on the release page. If they differ, delete the file and stop.
4. Ask me before you start the installer. I press the buttons in Windows myself.
   Don't turn off any Windows protection.
5. Then guide me, one step at a time, through "First start", "Connect Chrome" and "Connect an AI assistant".

Never ask for, read or type my Master Password, Secret Key, Emergency Kit, Chrome code or any exported
password file. If one shows up, tell me to hide it.
```

An AI chat on a website can't install anything, but it can explain the steps [above](#install) as you do them.

## First start

1. **Make a Master Password.** It needs at least 12 characters and must be hard to guess. The button for a 6-word
   passphrase makes a good one.
2. **Save the Emergency Kit**, print it, and delete the file. Keep the paper away from the PC. It holds your Secret Key,
   which you need on a new PC. Don't save it in OneDrive, Dropbox or Google Drive.
3. **Add your items**, or press **Import** and choose a CSV file from Chrome, Edge, Apple Passwords or 1Password.
   That file is readable by anyone, so delete it afterwards.
4. **Choose a backup folder** under **Settings / Backup**, best on another drive.

### Connect Chrome

1. In Chrome, open `chrome://extensions` and turn on **Developer mode**.
2. In Ahiram, open **Settings / Backup** and find **Chrome**. It shows a folder. Press **Copy** next to it.
3. In Chrome, press **Load unpacked** and choose that folder.
4. In Ahiram, press **Connect Chrome**. Click the Ahiram button in Chrome's toolbar and type the code.

From then on, click a sign-in box on a website to fill it in. After an update, press the reload arrow on Ahiram's card in
`chrome://extensions`.

### Connect an AI assistant

Ahiram speaks the [Model Context Protocol](https://modelcontextprotocol.io/), an open standard. It works with AI apps on
your PC that can start a local (stdio) MCP server. AI websites that only accept servers on the internet can't reach it.

1. Connect Chrome first, because that's where the sign-in happens.
2. In Ahiram, open **AI assistants**. Turn on only what may be asked for. Everything is off until you do.
3. Under **Connect an AI app**, press **Copy** and paste it into the AI app's MCP settings. It looks like this, with the
   folder on your PC:

   ```json
   {
     "mcpServers": {
       "ahiram": {
         "command": "C:\\Program Files\\Ahiram\\ahiram.exe",
         "args": ["--mcp"]
       }
     }
   }
   ```

4. Restart the AI app. Then ask it, for example: *"Open example.com and sign me in with Ahiram."*

You approve each request in the Ahiram window, unless you choose the AI app for that. Ahiram tells the assistant only "done"
or "no", never a password or card number.

**Know the limits.** Ahiram types into the web page. An AI that can see or control your browser could read what is filled in
there, most of all a new password or a card, because those forms aren't sent for you. After a sign-in, it can use that
account until you sign out. So allow only what you asked for.

## Update or remove

- **Update:** make a backup under **Settings / Backup**, close Ahiram, then install the new version over the old one.
  Your vault stays. **From 0.2.0:** uninstall it first, because Ahiram now lives in another folder. Otherwise you
  have two copies, and only the new one is locked. Then [connect Chrome](#connect-chrome) again from the new folder, and copy
  the new setup into your AI app.
- **Remove:** uninstall Ahiram in Windows Settings, under Apps. Your vault stays in `%LocalAppData%\StrongboxData` until you
  delete that folder yourself. The folder has the app's first name, so that older vaults keep opening.

## How it protects your data

- The vault is an encrypted database. Its key is locked with your Master Password **and** your Secret Key.
- Nothing listens on the internet. Chrome and AI apps talk to Ahiram inside your PC only.
- Secure notes, API keys and backup codes can't be asked for by Chrome or by an AI assistant at all.

[How it works, and what it can't protect against](docs/security-design.md) ·
[Privacy policy](docs/privacy.md) ·
[Report a security problem privately](SECURITY.md)

## Ideas and questions

**Have an idea? [Share it](https://github.com/thegreywolfyk-dev/ahiram-password-manager/discussions/new?category=ideas).**
You don't need to know how to program. Look through
[the ideas already there](https://github.com/thegreywolfyk-dev/ahiram-password-manager/discussions/categories/ideas) and
press the arrow on the ones you want too.

| I want to… | Go to |
| --- | --- |
| Suggest something new or better | [Ideas](https://github.com/thegreywolfyk-dev/ahiram-password-manager/discussions/categories/ideas) |
| Ask how something works | [Q&A](https://github.com/thegreywolfyk-dev/ahiram-password-manager/discussions/categories/q-a) |
| Say that something is broken | [Issues](https://github.com/thegreywolfyk-dev/ahiram-password-manager/issues/new/choose) |
| Report a security problem | [Privately, here](SECURITY.md) |
| Help with the code or the text | [Contributing](CONTRIBUTING.md) |

**What it doesn't do yet.** These are good places to start thinking:

- A signed installer, and updates from inside the app
- Browsers other than Chrome
- Phones, Mac or Linux
- Passkeys
- Checking for leaked passwords, which is hard to do while staying offline
- Languages other than English

Please don't post real passwords, keys or vault files anywhere, not even in a picture.

## Build it yourself

You need [Node.js 22+](https://nodejs.org/), [Rust](https://rustup.rs/) with the MSVC toolchain, Visual Studio Build Tools
with C++, [Strawberry Perl](https://strawberryperl.com/) and [NASM](https://www.nasm.us/), with Perl and NASM on your `PATH`.

```powershell
git clone https://github.com/thegreywolfyk-dev/ahiram-password-manager.git
cd ahiram-password-manager
npm ci
npm run tauri build
```

The installers are then in `src-tauri\target\release\bundle`.

To try it with a throwaway vault instead:

```powershell
$env:AHIRAM_DATA_DIR = "$env:TEMP\ahiram-dev"
npm run tauri dev
```

| Folder | What |
| --- | --- |
| `src/` | The screens, in React and TypeScript |
| `src-tauri/src/` | The vault, encryption, backups and Windows parts, in Rust |
| `src-tauri/tests/`, `tests/app/` | Tests of the vault, and of the real app with a real Chrome |
| `extension/` | The Chrome extension |

## The name

Ahiram was a king of Byblos, in today's Lebanon, about 3,000 years ago. His stone coffin carries a curse on whoever opens
it, in one of the oldest long texts in the Phoenician alphabet. It seemed a good name for something that should stay shut.

The app was called Strongbox until December 2026. It has nothing to do with the Strongbox app for iPhone and Mac.

## Licence

Copyright (c) 2026 thegreywolfyk-dev

Ahiram is free and open source, under the [GNU General Public License, version 3](LICENSE). In short:

- You may use it for anything, read it, change it and share it.
- If you pass on Ahiram or a changed version of it, pass on its source code too, under the same licence.
- It comes without any warranty.

Version 0.2.0 had a stricter licence file in its source. The GNU licence now covers that version too.
Parts made by others keep their own licences: see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
Please follow the [code of conduct](CODE_OF_CONDUCT.md).
