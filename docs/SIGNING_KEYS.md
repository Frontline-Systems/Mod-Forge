# Making the production update key

Do this once, before the first public release. It takes about ten minutes, on your own Windows PC.

ModForge refuses any update that is not signed with this key. Whoever has the private key and its password can send software to every ModForge user, so nobody else should ever see them. Do not paste either one into a chat, an issue, an email or a file in the repository. That includes AI assistants.

## 1. Make a password

In your password manager, generate a random password of 30 characters or more. Letters and digits only avoids problems on the command line. Save it as "ModForge update key".

## 2. Make the key

Open PowerShell in the ModForge folder:

```powershell
npm ci
mkdir "$HOME\ModForge-keys"
npx tauri signer generate -w "$HOME\ModForge-keys\modforge.key"
```

Type the password when asked. Do not use the `-p` option: it would leave the password in your PowerShell history.

You now have two files:

| File | What it is |
|---|---|
| `modforge.key` | **Private.** Never leaves your control |
| `modforge.key.pub` | Public. Safe to share |

## 3. Keep two copies

Store `modforge.key` in your password manager as an attachment, and on a USB stick kept somewhere safe. Keep the password separate from the USB stick. If the key or the password is lost, installed copies can never update again.

## 4. Give GitHub the key

On GitHub: Frontline-Systems/Mod-Forge, Settings, Secrets and variables, Actions. Replace both secrets:

| Secret | Value |
|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | The whole contents of `modforge.key` |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | The password |

To copy the key without showing it: `Get-Content "$HOME\ModForge-keys\modforge.key" -Raw | Set-Clipboard`. Afterwards copy something else, and clear clipboard history with Windows+V if you use it.

GitHub cannot show a secret again after it is saved.

## 5. Put the public key in ModForge

Replace the value of `pubkey` in `src-tauri/tauri.conf.json` with the contents of `modforge.key.pub`. This file is public, so you can send it to whoever is making the change.

## 6. Check it

Push a pre-release tag. The Release workflow makes a draft and publishes nothing by itself. If the key and `pubkey` do not match, Tauri prints a warning in the "tauri-action" step and the resulting update would be refused. Fix that before publishing.

Then delete `$HOME\ModForge-keys` if your two copies are safe.

## What this changes

Copies of ModForge already installed trust the old key. They need one manual install of the first release made with the new key. After that they update by themselves.

## If the key ever leaks

1. Delete both GitHub secrets.
2. Unpublish any release you did not make.
3. Make a new key with the steps above and release a new version.
4. Tell users to install that version by hand.

## Test keys

Update tests never use this key. `scripts/rehearsal.mjs` makes a throwaway key, signs the test versions and deletes it.
