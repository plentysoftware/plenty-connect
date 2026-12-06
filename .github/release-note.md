**A fix for 0.20.0.** With encryption required (the 0.20.0 default), two downloads were refused:

- picking up a file someone sent you with **Plenty Files** (Send through Plenty Connect);
- downloading map regions in **Plenty Maps** from the server.

Both are files that come back exactly as stored (a sent file is already sealed on the sender's phone), so the server now lets phones ask for them without the encrypted link. The request is still signed, and only the person a file was sent to can pick it up. Nothing else changes.

The Plenty Connect app is the same as 0.20.0 apart from its version number, which always matches the server's.
