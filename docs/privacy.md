# Privacy policy

For the Ahiram app for Windows and the Ahiram extension for Chrome. Last changed: 1 January 2027.

**In short: everything stays on your PC. Nobody behind Ahiram receives any of your data.** There is no account, no server, no
analytics, no advertising and no tracking.

## What the Chrome extension handles

It needs the Ahiram app on the same PC. The two talk through Chrome's native messaging, which doesn't use the internet.

| What | Why | How long the extension keeps it |
| --- | --- | --- |
| The address of the page you are on, and whether it has a sign-in or card box | So that the app can find the logins for that site, and only those | Not stored, or for a few minutes in memory together with a login you typed |
| Usernames and passwords you type into a web page | To offer to save them in the app | In Chrome's memory: up to 10 minutes, or up to 24 hours for a password that Ahiram made. Gone when you save or refuse, close the tab or close Chrome |
| The usernames saved for the site you are on, and the names and last digits of your cards on a payment page | To show you the menu to pick from | Up to 2 minutes in memory |
| The username, password or payment card you pick | To fill it into the page | A card for up to 3 seconds. A login isn't stored |
| A connection key | So that the app knows this Chrome was connected by you | Until you press Disconnect or remove the extension |

What you fill in goes to the website you are on, as if you had typed it yourself.

The extension reads pages only to find those boxes. It keeps no list of the pages you visit, and it loads no code from the
internet.

## What the app keeps

Your logins, cards, API keys, notes, backup codes and settings, in one encrypted file on your PC, and encrypted backups in the
folders you choose. [How that works](security-design.md).

Files you make yourself, such as a plain CSV export or the Emergency Kit, can be read by anyone who gets them.

## Face and fingerprint

Off until you turn it on. Windows checks your face, fingerprint or PIN on your PC. Ahiram never receives them, only an answer from
the PC's security chip that opens the vault.

## USB stick

If you choose to use one as a key, Ahiram writes a small random code to it, and nothing about you. It reads the stick's maker and
serial number for this and stores neither.

## AI assistants

This is off until you turn it on. An AI app that you connect can then ask Ahiram to sign in, make an account or fill in a card.
Ahiram tells it only whether that worked, never a password or card number. If you choose to approve requests inside the AI app,
Ahiram sends it the site and the shortened names of your matching logins or cards, so that you can pick one. An AI that can see
or control your browser can also see the page itself. What an AI app does with that is covered by its own privacy policy.

## Sharing

We don't collect, sell, share or transfer your data, and we don't use it for advertising, for credit decisions or to train AI.
No person can read it.

The use of information received from Google APIs will adhere to the
[Chrome Web Store User Data Policy](https://developer.chrome.com/docs/webstore/program-policies/user-data-faq), including the
Limited Use requirements.

## Other companies

- GitHub hosts the download, the code and the discussions. When you use its website,
  [GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement) applies.
- Ahiram's window uses Microsoft Edge WebView2, a part of Windows. If it is missing, the installer gets it from Microsoft.
  Ahiram tells it, and Windows, not to send crash reports of Ahiram. Windows has its own diagnostic settings for everything else.

## Deleting your data

Delete items in the app. To delete everything, uninstall Ahiram, delete the folder `%LocalAppData%\StrongboxData` and your backup
folders, and remove the extension from Chrome.

## Questions and changes

Ask in [Q&A](https://github.com/thegreywolfyk-dev/ahiram-password-manager/discussions/categories/q-a), or
[privately](https://github.com/thegreywolfyk-dev/ahiram-password-manager/security/advisories/new) if it is about security. Never
send a password. Every change of this page is visible in
[its history](https://github.com/thegreywolfyk-dev/ahiram-password-manager/commits/main/docs/privacy.md).
