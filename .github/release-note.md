**Plenty Connect is now in beta.** From 0.20.0 the server, the Plenty Connect app and every Plenty app share one version number and the beta label.

**Safer.** A full security review, with every finding fixed:
- Phones now sign the key that encrypts the server's answers, so nobody on your network can read them. Older apps keep working until they update.
- Encryption between phones and the server is required by default. A phone that joined before Plenty Connect 0.2.0 needs to join again (scan a new code).
- Calendar links from people who aren't admins can't reach your home network.
- Names, settings and the activity log are sealed on disk, and the log is kept for 90 days. Database files can only be read by the server.
- Sign-in limits now apply to each name, so people outside can't lock everyone out.
- Storage limits count everything, and nobody can take over another person's records.
- If you use a reverse proxy on another machine, set `PLENTY_TRUSTED_PROXIES` (see docs/configuration.md). Without it, everything through that proxy counts as "away from home". A Cloudflare tunnel needs nothing: tunnel visitors are away from home anyway.

**New for the Plenty apps:**
- **Weather** syncs your places and settings, always private.
- **Mail** keeps a locked backup of its settings (never mail or passwords). An admin can delete one.
- **Home Assistant for apps.** On the Home Assistant tab, tick the scenes, lights and scripts people may use. Plenty Clock can then start a scene when an alarm rings. Tip: set up a few scenes in Home Assistant, like "Wake up" and "Bedtime", and tick those.
- **Music:** connect your Jellyfin once on the Music tab, and everyone signs in to Plenty Music without a password. "Carry on elsewhere" picks up the same song on your other device.
- **Files:** send a file to someone on the server at full quality, sealed end to end. The server can't read it or its name, and it's gone after 7 days.
- **Calendar:** anyone can share a calendar link with the family, share links can expire, and deleting a calendar takes its events to Recently deleted too.
- **Notes:** locked notes stay locked on the web page, attachments show and download, and history says who changed what and on which phone.
- **Talk:** notes on calls travel with your calls.
- Fields an older app doesn't know about are kept, so an older phone can't wipe newer details.

**The web page:** clearer text boxes and colours, real on/off switches, the page's own dialogs (no browser pop-ups), a small Sections menu on phones, a Recordings tab with transcripts, shopping lists, devices shown on each tab, Download everything, and a list of where the page is signed in.

**The Plenty Connect app:** the new family settings layout, a tidier admin area with its own icons, Add a device matching the web page, and every setting the web page has (Music, Plants, Warranties, Home Assistant for apps, sending files, calendar share links).

Update the server and this app together, then update your Plenty apps to 0.20.0.
