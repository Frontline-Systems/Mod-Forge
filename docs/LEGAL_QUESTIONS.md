# Questions for a UK software IP solicitor — ModForge Core Runtime

Not legal advice. Prepared so the meeting is short. ModForge is a free, non-commercial, single-player modding tool (Frontline Systems).

## Confirmed in the statutes (as published on legislation.gov.uk)
- CDPA 1988 s.50B: a lawful user may decompile a program only if necessary to obtain information needed to make an independent program interoperate, the information is used only for that, and (s.50B(3)) it is not readily available to them.
- CDPA s.296A: contract terms cannot remove the s.50B decompilation permission or the s.50BA observing/studying/testing permission.
- Rockstar's published single-player mods statement: Take-Two "generally will not take legal action" for single-player, non-commercial projects that respect third-party IP; it is expressly not a licence and can be withdrawn.
- Rockstar documents an official launcher setting to run Story Mode without BattlEye.

## Unresolved (please advise)
1. Does loading our own library into the game process (via an ASI loader) and calling the game's internal functions count as an act needing a licence, or is it "interoperability" within s.50B / s.50BA?
2. s.50B(3)(a): open-source hooks and public native documentation exist. Does that make decompilation "not necessary" for us? Which information counts as "readily available"?
3. May we observe the program's behaviour at run time (s.50BA) to find where native-function dispatch lives in a build, without decompiling? Where is the line?
4. If we analyse our own copy, can the resulting per-build data (offsets/signatures) be published in a free tool? Under what conditions and attribution?
5. The Rockstar/Take-Two EULA and Social Club terms: do they bind us in a way that s.296A does not override? Any exposure for users?
6. Does reading a save-encryption key or deriving it locally engage s.296 (devices circumventing copy-protection) or the Computer Misuse Act? (Separate from runtime, same project.)
7. Anti-cheat: is a documented, user-controlled Story Mode BattlEye opt-out sufficient for us to ask users to use it? Any risk we should disclose in-app?
8. Distribution: bundling MIT components (ASI loader) with notices; trade marks (names "GTA", "Rockstar") in the UI and docs.
9. Is a written enquiry to Rockstar/Take-Two advisable, and would asking affect our position?
10. Insurance/liability for a free tool: what disclaimers are appropriate?

## Rules we are following meanwhile
No executable analysis, no anti-cheat interaction, no Online features, no key material shipped.
