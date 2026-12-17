# Testing Save Studio with real PC saves

Goal: find out whether ModForge's assumptions about GTA V Legacy, GTA V Enhanced and RDR2 saves are right. **Nothing here edits a save.** ModForge only reads, copies and backs up.

## Safety rules
- Work only on **copies**. Before you start, copy your whole save folder somewhere safe (for example `Documents\Rockstar Games` to a folder on another drive). That is your own insurance, separate from ModForge.
- Close the game before copying. Do not run the game against files ModForge restored until you have tested the restore on a copy.
- Never use a save you cannot replace for the *restore* test.
- Legacy and Enhanced are separate. Test them separately and say which edition each file came from.

## Where the saves are (as reported by third parties; correcting this is part of the test)
- GTA V Legacy: `Documents\Rockstar Games\GTA V\Profiles\<8 characters>\`
- GTA V Enhanced: `Documents\Rockstar Games\GTAV Enhanced\Profiles\<8 characters>\`
- RDR2: `Documents\Rockstar Games\Red Dead Redemption 2\Profiles\<8 characters>\`
- Files are named like `SGTA50000` (GTA V) and `SRDR30000` (RDR2).

## Test A: automatic detection
1. Open ModForge → Save Studio → **PC Save Manager** → **Scan this PC**.
2. Note for each game: did the folder show as found? How many saves? Do names match what is on disk?
3. If a folder shows "Folder not found" but you know it exists, note its exact real path.

## Test B: manual folder and file import (also tests copies)
1. Pick a game with the edition buttons, then **Scan a folder…** and choose your *copy* of the profile folder.
2. Then **Import a file…** and choose one save file from the copy. The status must say your original was not changed.
3. Open **Import & Export** and export that save to an empty folder. Confirm the exported file is byte-identical (File Explorer properties, or in PowerShell: `Get-FileHash <file>` on both).

## Test C: inspection
1. **Save Explorer** → pick a save.
2. Note: identification verdict, header fields (title, version), and whether the payload is shown as Protected.
3. Anything labelled "Unverified" or "Not recognised" is a finding, not a failure: write down the file name and size.

## Test D: backup, restore, compare (on copies only)
1. **Backup Manager** → preview → **Back up and verify**. It must show Verified.
2. Make a second copy of the save, then change nothing. **Save Comparison** of the two: expect Identical.
3. Play briefly on the *copy* profile if you want a different save, or use two different slots. Compare them: header and byte differences should be reported, not game data.
4. **Restore Centre**: restore the backup onto the copy. Confirm a safety backup was taken and the file hash matches the original.

## Record the results
1. In **PC Save Manager → Detection report → Create report…**, save the report to a normal folder (not a game folder). It lists names, sizes, hashes, header fields and verdicts, never save contents, and removes your Windows user name.
2. Fill in the table below and send both to the developer.

| Game / edition | Folder found? | Saves seen | File name pattern | Verdict | Header title read correctly? | Unsupported / odd notes |
|---|---|---|---|---|---|---|
| GTA V Legacy | | | | | | |
| GTA V Enhanced | | | | | | |
| RDR2 | | | | | | |

Also note: ModForge version, Windows version, launcher (Rockstar / Steam / Epic), and anything that surprised you.

## What the results change
Wrong folder names, naming patterns, header offsets or "Unverified" verdicts get corrected in the adapters and the compatibility docs. Editing stays off until a format is validated.
