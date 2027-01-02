# Changes

## 0.5.0, January 2027

- **Use a normal USB stick as a key.** Plug it in and Ahiram opens, with no PIN and no password. Pull it out and Ahiram locks at
  once. It works on one PC only and gets a new code every time, so an old copy of it stops working. Off until you choose a stick
  in **Settings / Backup**. Anyone holding the stick at your signed-in PC can open the vault, so keep it with you.
  [What it can and can't do](docs/security-design.md#usb-stick).
- **Create fresh backup and delete old ones** now also deletes the copies of this vault that Ahiram kept when you restored a backup.

## 0.4.0, January 2027

- **Open Ahiram with your face, fingerprint or Windows PIN**, through Windows Hello. It's off until you turn it on in
  **Settings / Backup**, and it needs a PC with a security chip (TPM 2.0). The Master Password always keeps working.
  [How it is protected](docs/security-design.md#face-fingerprint-or-windows-pin).
- Chrome: the toolbar button tells people who don't have the Ahiram app yet where to get it.
- Chrome: everything is ready for a second copy of the extension, from the Chrome Web Store.
- A [privacy policy](docs/privacy.md).
- Chrome: safer against pages that try to trick you or the extension. A click counts only after the Ahiram box has stood still
  for a moment, and nothing is filled into pages in a sandbox, boxes outside the page, or forms sent without encryption.
- Chrome: the browser itself now keeps the extension's own pages off the internet.
- Chrome: after 30 different logins or cards in an hour, Ahiram stops giving more until you lock and unlock it.
- **AI assistants:** a password filled for an assistant stays dots, also when "Show password" is pressed, and it leaves the page
  after a minute if the sign-in doesn't go through. Card numbers show as dots too.
- Crash reports of Ahiram are no longer offered to Microsoft, because they can hold a piece of memory.
- The place of your Emergency Kit is now kept inside the encrypted vault.

## 0.3.0, December 2026

- **AI assistants:** you now approve requests in the Ahiram window. Approving in the AI app is a choice you make yourself. If you
  had chosen it before, it stays.
- **AI assistants:** the texts now say plainly that an AI which controls your browser could read what is filled in on a page.
- **Locked by default:** Ahiram installs into `Program Files`, where nothing can change it without your yes. Uninstall 0.2.0 first.
  Your vault stays.
- Each release now has a public proof that GitHub built it from this code.
- Messages such as "Copied" are read aloud by screen readers.
- Ahiram is now open source, under the GNU General Public License, version 3. This covers 0.2.0 too.

## 0.2.0, December 2026

- **New name: Ahiram.** It was called Strongbox. Vaults, backups, Emergency Kits and the Chrome connection from before keep
  working. The vault folder and the backup files keep their old names on purpose.
- The program file is now `ahiram.exe`. If an AI app starts it, copy the new setup from the **AI assistants** page.
- Chrome: its own password list no longer opens on top of Ahiram, and the Ahiram menu opens at once.
- AI assistants: works with any AI app that can run a local MCP server, not one brand.
  The argument is now `--mcp`. The switches start off again after an update from 0.1.0.

## 0.1.0, December 2026

- Encrypted vault on this PC, opened with a Master Password and a Secret Key
- Logins, payment cards, API keys, secure notes and backup codes
- Automatic groups and your own groups
- Chrome extension that fills logins and payment cards
- AI assistants can ask for a sign-in, a new account or a card. You approve each one
- Password generator, Watchtower, Quick Search and Trash
- Daily encrypted backups, restore, import and export
