# Security policy

## Report a problem

**Please don't open a public issue for a security problem.**

Use [Report a vulnerability](https://github.com/thegreywolfyk-dev/ahiram-password-manager/security/advisories/new)
instead. Only the maintainer can read it. Tell us:

- what goes wrong, and what someone could do with it
- the steps to see it, with made-up data only
- the version or commit, and your Windows version

Never send a real password, Secret Key, Emergency Kit or vault file.

This is a one-person project, so there is no promised reply time. You'll be
credited in the fix if you want to be.

## Which version gets fixes

Only the newest version on `main`.

## Status

Ahiram is a **test version**. No outside security professional has audited it.
Don't store real passwords in it. How it works and what it can't protect against
is in [docs/security-design.md](docs/security-design.md).

## Not counted as a vulnerability

- A program that already runs as you, or as an administrator, on an unlocked PC
- Someone who has your Master Password and your Secret Key
- Losing both of those: nobody can open the vault then, on purpose
