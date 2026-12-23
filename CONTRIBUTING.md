# Helping with Ahiram

You can help without writing code:

- **Ideas:** [share one, or vote on others](https://github.com/thegreywolfyk-dev/ahiram-password-manager/discussions/categories/ideas).
- **Questions:** [ask or answer in Q&A](https://github.com/thegreywolfyk-dev/ahiram-password-manager/discussions/categories/q-a).
- **Something is broken:** [open an issue](https://github.com/thegreywolfyk-dev/ahiram-password-manager/issues/new/choose).
- **A security problem:** follow [SECURITY.md](SECURITY.md). Please don't open an issue for it.

## What happens with an idea

People vote on it and talk about it. When the maintainer decides to build it, it becomes an issue, and anyone may offer to
do it. Not every idea fits: Ahiram stays on your own PC, and notes, API keys and backup codes stay out of reach for
the browser and for AI assistants. This is a one-person project, so an answer can take a while.

## Before you write code

Share the idea or open an issue first for anything bigger than a small fix. Ahiram is under
the [GNU General Public License, version 3](LICENSE), and so is every change you offer. Offer only work that you have the
right to share.

## Rules for a change

1. Work on a branch and open a pull request to `main`. One subject per pull request.
2. Use made-up data only, in code, tests, screenshots and issues.
3. Add a test that fails without your change when it touches how something behaves.
4. Keep these promises: secrets reach the screen only when asked for, and the
   browser extension and AI assistants can never reach notes, API keys or backup codes.
5. Don't write your own cryptography. A new library needs a reason.
6. Pin every GitHub Action to a full commit number.
7. `main` takes a change only when the `tests-passed` check is green.

## Check it before you send it

```powershell
npm ci
npm run build
npm test
npm audit
cd src-tauri
cargo test --locked -- --test-threads=1
cargo audit
```

The Rust tests use the Windows clipboard, so don't copy anything while they run.

GitHub runs all of this for every pull request. It also runs `tests/app`: the real app
and a real Chrome, with a throwaway vault and made-up data.
Building is explained in the [README](README.md#build-it-yourself).
