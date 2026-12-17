# GTA VI Character Studio: research log and plan

Status: **research only. Nothing is implemented or claimed.** The desktop Character Studio screen says "not supported yet".

## What public sources say (third-party, unverified by ModForge)
- Press reports describe Save Garage editing Jason's and Lucia's hairstyles, tattoos, outfits and body types in story saves, using decrypted save data. A separate MIT-licensed community editor edits already-decrypted data.
- ModForge has not examined any GTA VI save, so it knows nothing about the real field layout, clothing component identifiers, or whether NPC clothing is representable.
- Material from alleged leaks of Rockstar internal documents appeared in search results. ModForge does not use it: it is likely stolen proprietary material.

## Blockers
1. No decrypted GTA VI save is available to the project, and decryption is covered by the PS5 blocker (AUTHORISED_PROCESSING.md).
2. No verified outfit or component identifiers. ModForge will not guess or invent them.
3. Even with a readable save, whether an NPC outfit is valid on Jason or Lucia depends on model compatibility, component dependencies and animation behaviour. These need experiments on copies.

## Legitimate routes to authorised test data (to pursue, in this order)
1. **Your own saves, exported legitimately.** If Joe owns GTA VI and has already exported a decrypted copy of his own save through a lawful route, that file alone allows read-only structure research. ModForge never makes the PS5 side of this happen itself.
2. **Permission from the operator** of the decrypt service (see AUTHORISED_PROCESSING.md) to process Joe's own test saves.
3. **Community tool authors** who may share structure notes under a licence that allows reuse. Licence must be checked first. No GPL code is ported.
4. **PC release, if and when one exists.** A PC save would let ModForge study the structure without any console service.
5. Do not use leaked material, key extraction or bypasses.

## Research plan once test data exists
1. Read-only parse of the decrypted container: header, versions, sections. Document every field with how it was verified.
2. Diff saves differing by one in-game change (change one hairstyle, save, compare) to map appearance fields. Record only what is demonstrated.
3. Map the outfit structure: which fields hold component ids, whether they index a table inside the save or reference game assets.
4. Only then test NPC-component assignment on copies; document compatibility, dependencies and failures per outfit.
5. Add an adapter capability per verified item (never per guess). Unverified options stay hidden. Preview: a structured editor first, with the live-preview limitation stated.

## Product rules
Backup before apply, restore original appearance, save comparison, custom presets and a clear "verified for build X" label on every option.
