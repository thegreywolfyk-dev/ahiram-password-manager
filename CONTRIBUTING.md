# Helping with Strongbox

Bug reports and ideas are welcome. For a security problem, follow
[SECURITY.md](SECURITY.md) instead of opening an issue.

## Before you write code

Open an issue first for anything bigger than a small fix. Strongbox is licensed
for personal use only, and section 3 of the [LICENSE](LICENSE) covers changes you offer.

## Rules for a change

1. Work on a branch and open a pull request to `main`. One subject per pull request.
2. Use made-up data only, in code, tests, screenshots and issues.
3. Add a test that fails without your change when it touches how something behaves.
4. Keep these promises: secrets reach the screen only when asked for, and the
   browser extension and AI assistants can never reach notes, API keys or backup codes.
5. Don't write your own cryptography. A new library needs a reason.
6. Pin every GitHub Action to a full commit number.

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
