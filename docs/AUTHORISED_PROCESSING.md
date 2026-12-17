# Authorised PS5 processing: approach to the GarlicSaves operator

Status: **decision made to pursue the Save Garage project's official contact route; no contact has been made by ModForge and nothing is integrated.** ModForge integrates nothing until there is written permission and the terms, costs, limits and data handling are understood.

## What is known
- Community tools (Save Garage, by developer "HGM", GPLv3) hand the decrypt/re-encrypt step to a remote service called GarlicSaves. The operator's identity, terms of service, privacy policy, API (if any) and pricing were **not found** in this research.
- A search surfaced `garlic-web.pages.dev/terms`: that is an unrelated recipe app ("Garlic", operated by an independent developer in Indonesia). It is **not** GarlicSaves and must not be treated as its terms.
- The only realistic contact routes are through the Save Garage project (its GitHub/SourceForge pages) or whatever contact the GarlicSaves service itself publishes. Joe should confirm the right route; ModForge cannot send messages.

## Questions to put to the operator
1. Who operates the service (legal entity, jurisdiction)? Do you grant ModForge written permission to call it from a separate product, and under what licence?
2. Is there a supported API, authentication scheme, versioning and SLA, or would ModForge be scraping an app-only interface (not acceptable)?
3. Costs, rate limits, quotas, and what happens at scale. ModForge is free to users.
4. Data handling: what is uploaded, where it is processed, retention, deletion on request, logging, sub-processors, breach notification.
5. Which games and platforms are supported, and the process for GTA VI updates breaking things.
6. Do you hold or claim any rights over the decryption method, and does your service operate under any permission from the platform holder?
7. Exclusivity or non-compete terms.

## Risk to settle before any integration (not just a licence question)
Even with the operator's permission, the PlayStation terms reportedly prohibit circumventing encryption or security. Press coverage of Save Garage notes possible account action for users, and no confirmed bans were found. A service agreement with GarlicSaves does not change Sony's terms. Legal advice is advisable, and the app would need a plain warning to users.

## Decision gate
Integrate only if: written permission, acceptable terms/costs, acceptable data handling, and a legal view on the platform-terms risk. Until then `ps5_save_process` stays `capability_unavailable`.

## How it would plug in
As an allow-listed worker operation (server-side) behind the existing `/api/v1/jobs` API, with the existing consent dialog. No desktop or API redesign is needed.


## Draft enquiry (for the project owner to send; edit as needed)
> Subject: Licensing and permission question: Frontline Systems / ModForge
>
> Hello, I'm building ModForge, a free Windows save-management tool, independently of Save Garage (no Save Garage code is used). I'd like to understand whether the remote decrypt/re-encrypt service that Save Garage relies on is available for authorised integration by a separate product, and on what terms. Could you tell me: (1) who operates the service and under what legal entity; (2) whether a supported API and written permission/licence exist; (3) costs, rate limits and quotas; (4) what data is uploaded, where it is processed, how long it is kept and how users can delete it; (5) which games are supported and how game updates are handled; (6) any exclusivity terms; (7) whether the service operates with any permission from the platform holder. We will not integrate anything without written permission. Thank you, Joe, Frontline Systems.

Send it only through the Save Garage project's official channels (its repository issue tracker or published contact), and do not post private details.

## Outstanding dependencies (all must be satisfied before any integration)
Licence/permission in writing; acceptable costs and limits; acceptable data handling; a review of the PlayStation terms (legal advice advisable); and an operational, tested worker operation behind the existing API.
