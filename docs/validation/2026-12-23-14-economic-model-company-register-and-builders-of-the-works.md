# 2026-12-23: Economic model: company register and builders of the works

**Company register.** The interface description of the Ministry of Justice ("FBW-WebServices (HVD) Schnittstellenbeschreibung", version 1.3, with the XML schemas) can be downloaded without a login from JustizOnline (page "Informationsweiterverwendung", API documentation, read 2026-12-23). It confirms the address
`https://justizonline.gv.at/jop/api/at.gv.justiz.fbw/ws`, the header `X-API-KEY`, SOAP 1.1 and 1.2, status 429 above the load limit, the search for documents by register number and the document type 48 for annual accounts. A request without a key gets status 401.
Tested without a key: messages against the examples of the description, choice of the newest accounts in XML, removal of the parts about persons, skipping without the variable. **Not tested**: a real answer, and the layout of the accounts.

**Builders.** The sample of open awards has 1,771 award lines without duplicates, of which about 60 for site preparation, bridges, tunnels, pipelines, roads and water works. Nine companies have two or more. The weights are counts of a sample, not market shares; water works alone (code 4524) have three awards, too few for a list of their own.
