**Plenty Connect 0.30.2 (beta): fixes from the first look at 0.30.0**

- **Settings › Plenty Connect, Last synced:** says when this phone last synced (its newest app's sync, the same time as the phone's line on the web page), and Sync now brings it up to date. Before, it always said "Not synced yet".
- **The new icon:** the app's launcher icon (and its one-colour themed icon), the web page's icon and the F-Droid listing now show the redesign's icon: the Plenty shield and tree inside the sync arrows, with the gold server badge.
- **Home, This phone:** every joined app says when it last synced. Before, apps joined by Join all my apps said "Already joined" while Restock gave its time.
- **People:** Every phone and tablet counts phones, then connections ("1 phone · 20 connections"). Before, it counted each app on a phone as a phone.
- **A phone's list:** each phone is "Declan's Google Pixel 6a", with its apps under it as Talk, Calendar, Notes, To Do. On a phone's page, Restock has its name (not `org.plentysoftware.restock`) and, as it syncs with the Restock inside the server, says so (or the time it last synced, on the phone you're holding), not "never synced". The web page names Restock the same way.
- **Server, Home Assistant:** says Linked when it is. Before, it always said Not linked.

Everything in 0.30.0 still holds: the server and the phone app in Rust, the redesign, and apps switching on at their first sync.

**Trying it on your server:** this beta isn't `latest` yet. Copy your data folder first, then change the image to `ghcr.io/plentysoftware/plenty-connect:0.30` and restart. To go back, change it to `ghcr.io/plentysoftware/plenty-connect:node` (the last Node server, 0.22.0) and restart: it opens the same data folder. Server and app: 0.30.2.
