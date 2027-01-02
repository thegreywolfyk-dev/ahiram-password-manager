# How Ahiram protects your data

This describes the design. It isn't an audit, and no outside professional has done one.

## The vault

1. Your Master Password and a random Secret Key go through **Argon2id** (64 MiB, 3 rounds) to make a key.
2. That key unlocks a random 256-bit vault key, wrapped with **AES-256-GCM**, in `vault.header`.
3. The vault key opens `vault.db`, one **SQLCipher** database. Titles, addresses, usernames and tags are encrypted too.

The vault is in `%LocalAppData%\StrongboxData`. The folder, the backup files and a few labels inside the encryption keep the
app's first name, Strongbox, so that older vaults keep opening.

Beside the vault are a few small files that aren't encrypted, because Ahiram needs them before you unlock: the settings (such as
the lock time and the backup folders), the dates and state of backups, and the link for Chrome. `vault.header` holds the vault's
ID, which is the first six characters of the Secret Key; the other 26 are the secret part. No title, address, username, password
or card is in any of them.

The Secret Key is kept on the PC with Windows DPAPI, so on that PC you type only the Master Password. On a new PC you need
both. A Master Password needs at least 12 characters and the top score of the zxcvbn estimator.

Ahiram has no cryptography of its own. It uses the `argon2` and `aes-gcm` crates and SQLCipher.

## Face, fingerprint or Windows PIN

This is off until you turn it on with your Master Password. The Master Password keeps working always.

- Windows Hello checks your face or fingerprint. Ahiram never sees them, and nothing about them leaves the PC.
- A bare "yes" from Windows would be easy to fake, so Ahiram doesn't use one. Windows makes a private key and uses it only after
  Hello says yes. Its signature over a random challenge becomes the key (HMAC-SHA256) that unwraps the vault key
  (AES-256-GCM). The file `hello.key` holds the challenge and the wrapped key, and is encrypted with DPAPI too. Reading it, as
  you or from a stolen disk, isn't enough.
- It needs a security chip (TPM 2.0), because without one a stolen disk would allow guessing the PIN without limit. Ahiram checks
  that the PC has the chip. Windows decides where it puts the key, and its documentation says it uses the chip when there is one.
- The Master Password is asked for every 14 days. That is a reminder, so that you don't forget it, not a defence.
- A new Master Password, restoring a backup or turning it off deletes the file and the key. Backups never contain them.
- An answer doesn't count if the PC slept or was locked while Windows was asking.

Windows lets you use the PIN instead of your face. So **anyone who knows your Windows PIN, or has a face or fingerprint saved in
your Windows account, could open the vault** on your PC. If others know that PIN, leave this off.

## USB stick

A way in of its own, also off until you turn it on with your Master Password. Plug the stick in and the vault opens, with no PIN.
Pull it out and the vault locks, if the stick opened it. Your files on the stick stay as they are.

**What that means.** The stick is the whole key on this PC. Anyone who has it and can use the PC while you're signed in to Windows
can open the vault. If someone takes the PC and the stick together, only your Windows sign-in is left in the way. And while the
stick is in, a program running as you could open the vault without you seeing a question, even if Ahiram is locked. So keep the
stick with you, and don't leave it plugged in. Windows Hello is safer there, because it always asks a person.

- The stick holds 32 random bytes in the folder `Ahiram key`, and nothing about you or your vault. The PC's security chip
  (TPM 2.0) holds a private key that it never gives out. The chip's signature (RSA, PKCS #1 v1.5) over a random challenge and the
  bytes on the stick together become the key (HMAC-SHA256) that unwraps the vault key. The file `stick.key` holds the challenge
  and the wrapped key, encrypted with DPAPI too. So the stick is no use on another PC, and the PC alone can't open the vault.
- After every use Ahiram writes a new secret to the stick, and the one before stops working. Until the new one is surely on the
  stick both work, so pulling it out too early can't lock you out of it. Settings then says that the old one still works.
- Each code is on the stick three times, and Ahiram reads each copy back from the stick itself, because a worn stick can change
  or lose what it holds. One good copy is enough. If none is left, the Master Password still opens the vault.
- The stick's maker, product and serial number, which Windows reads from it, go into the key as well. Files copied to another
  stick don't work.
- If a copy was used before you, your own stick is the one that is refused, and Ahiram tells you that there may be a copy.
- Ahiram looks about three times a second whether the stick is still there. Pulling it out also ends away time.
- Only a stick that was out before counts as plugged in, and never while Windows is locked or just woke up. If it was in all along,
  press "Use USB stick". Otherwise a lock would open again by itself. Ahiram shows its window when a stick opens it.
- The Master Password is asked for every 14 days. A new one, or restoring a backup, turns the stick off.
- Lost it? Open the vault with your Master Password and turn the stick off in Settings. It then opens nothing.

**It isn't a real security key.** A security key has a chip that never gives its secret away. A normal stick gives its files to
any program that asks. Someone who copies the stick, makes another one report the same serial number and uses it at your
signed-in PC gets in, if they do it before you use the stick again. Some cheap sticks have no serial number of their own, and then
copying is easier. A program that runs as you can read the stick and Ahiram's file, ask the chip to sign, and put old files back.

## The program itself

The installer puts Ahiram into `Program Files`. Windows lets only administrators change files there, so a program that runs as
you can't swap Ahiram or its Chrome extension without a permission prompt. GitHub builds each release from this code and signs
a public proof of that, which `gh attestation verify` checks. The installer has no paid certificate yet.

## While it runs

- It locks after a time without use, when Windows locks or sleeps, and when you press Lock or quit.
- A secret reaches the screen only when you press Reveal. Copying happens in Rust, not in the page.
- The clipboard is cleared after a time, if it still holds that secret, and Windows clipboard history leaves it out.
- Secret text and keys are wiped from memory after use where Ahiram controls the memory.
- The window can open only its own pages. Crash reports of the app and its web engine aren't sent to Microsoft.
- Windows is asked to keep the window out of screenshots and recordings.

## Chrome extension

- The extension talks to a second copy of `ahiram.exe`, which talks to the open app through a named pipe that only
  your Windows user may open. Both ends must be the same program file.
- It is connected once with a code from the app. The app stores only a hash of the connection token, inside the vault.
- The **app**, not the extension, decides which site a login belongs to, using the Public Suffix List.
- Only logins and payment cards can be asked for. There is no command for notes, API keys or backup codes.
- It keeps no passwords itself, and nothing is filled until you pick it or approve it.
- A click counts only when a person made it and the Ahiram box was in sight, uncovered and still for half a second.
- It fills nothing into a page in a sandbox, a card box outside the page, or a form that is sent without encryption.
- After 30 different logins or cards in an hour the app gives no more until you lock and unlock it.
- Chrome's own rules stop the extension's background part and popup from reaching the internet.

## AI assistants

- `ahiram.exe --mcp` is a small local MCP server with three tools: `sign_in`, `sign_up` and `fill_card`.
- Each has its own switch, off by default, and every request needs a yes from you.
- That yes is given in the Ahiram window. You can choose to give it in the AI app instead.
- The answer is only that it worked or didn't. Usernames, passwords and card numbers are not in it. A form shown inside the
  AI app does list account names, shortened, so that you can choose.
- A password filled for an assistant stays dots, also after "Show password", and a sign-in that hasn't gone through after a
  minute loses its password again. Card numbers and codes show as dots.
- It never presses Pay and never sends a sign-up form.
- Ahiram writes each request that reached you in an activity list the assistant can't change.
- **Away time** lets requests you approve in the AI app work while the PC is locked. It's off by default and ends by itself.

## What it can't protect against

- **A program running as you.** While the vault is open, malware can read memory, press keys or replace files you can change.
- **A program that changes where others look.** The program folder is locked, but Chrome and your AI app keep their own notes of
  where to find Ahiram, and a program running as you can change those. It still can't open the vault that way, but Chrome could
  then hand it what you type into a sign-in form to save.
- **Your AI app.** If you choose to approve inside it, its settings, or a program that pretends to be it, could answer for you.
  After a sign-in, the assistant can do what that account can do.
- **An AI that can see or control your browser.** Ahiram never tells it a password or card, but types them into the page, and
  it could read them there. The dots stop one that only looks at the screen, not one that reads the page's code or can run
  scripts in it. New passwords and cards stay in the form until you or the assistant send it.
- **A fake question.** With Windows Hello on, a program running as you can also make Windows ask for your face. If you say yes to a
  question you didn't start, that program could open the vault.
- **A stick that stays in.** With a USB stick as a key there is no question at all: while it's plugged in, a program running as you
  could open the vault, also when Ahiram is locked.
- **A keylogger**, or someone who has both the Master Password and the Secret Key.
- **Files you export.** A plain CSV export, a CSV you import and the Emergency Kit are readable until you delete them, and
  deleting on an SSD may leave traces.
- **SQLCipher's own memory.** It holds the vault key while the vault is open, and Ahiram can't wipe that itself.
- **Old backups.** They open with the password from when they were made. Changing the vault key too, and deleting old
  backups, solves that.
- **Losing both keys.** There is no way back in.

## Tests

`src-tauri/tests` covers, among others: wrong and weak passwords, changed files, secrets readable on disk, interrupted password
changes and restores, sites that look alike, and requests nobody approved. All test data is made up.

The automatic tests use a made-up signature for Windows Hello, and a folder in place of a USB stick. The real things were tried by
hand on one PC in January 2027: a Windows PIN, a security chip and a USB stick, with a made-up vault. That was before the stick
worked without the PIN.

Not tested yet: a real stick without the PIN, and locking when it's pulled out, locking on real sleep, a real payment page, and Windows Hello with a real face or fingerprint.
