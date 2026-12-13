**Plenty Connect 0.30.0 (beta): rewritten in Rust, with a new look**

- **The server and the phone app are rewritten in Rust** (on Plenty Core). Same protocol, same answers, same data folder: apps that haven't moved to Rust keep syncing exactly as before, and the phone app updates in place and stays joined. The server uses far less memory (about 32 MB instead of about 190 MB).
- **A new look for the app and the web page:** navy and Plenty green, the same in both. The app has Home (everything's in step, the numbers, what needs you), Apps (each app's own icon, search), a page for each app (Sync now and Resync side by side, what's shared with the household, its server pages), People and Server. The web page has the same four tabs down the side, a second column, and every app's page in one pattern with tabs.
- **Apps switch on by themselves.** The first time anyone's phone syncs an app nobody has decided on, it switches on. An app an admin has turned off stays off, and the phone says so in plain words: "Can't sync Notes. Your admin has turned it off on this server. Ask them to turn it on. Nothing on this phone is lost."
- **People who aren't admins** see a simple joined screen in the app: their apps, and who looks after the server.
- **Two-step sign-in** asks "Is this you signing in?" with big number buttons and It's not me.
- **Dates on the web page** are always Australian ("Sunday 13 December 2026, 3:02 am"), whatever the browser's language.

**Trying it on your server:** this beta isn't `latest` yet. Copy your data folder first, then change the image to `ghcr.io/plentysoftware/plenty-connect:0.30` and restart. To go back, change it to `ghcr.io/plentysoftware/plenty-connect:node` (the last Node server, 0.22.0) and restart: it opens the same data folder. Server and app: 0.30.0.
