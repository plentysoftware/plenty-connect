**Plenty Connect 0.36.0 (beta): the foundations**

- **App lock covers everything:** while it's up, nothing of the app under it is shown or read out, and it's there before anything else as you come back to the app.
- **Home and away addresses, either one enough:** the server's addresses are "at home (optional)" and "away from home". Phones use the one at home on Wi-Fi and the other when they're out, and Settings › Plenty Connect says which one is in use now.
- **Server health on Home:** admins see what needs fixing first, in words (last night's backup, a nearly full disk, a newer server), else when it last backed up.
- **Roles:** each person is an Admin, Adult, Teen, Child or Carer (Adult by default), picked on their page.
- **Waiting for you:** when a teen or a child asks for something that needs an adult's OK, it goes to the admins only, and they Allow or Refuse it from the Server tab.
- **Instant sync (server):** phones that give the server a UnifiedPush address hear a tiny ping and sync within seconds; the rest sync every 15 minutes as before. Admins can turn it off.
- **The household's region and defaults (server):** which countries' maps and scam lists to fetch, and the time and date format, units, currency, first day and theme for people who join, each "Use device default" until set.
- **Email (server, off by default):** link your own mail server or an email service to get the admins' notices by email, with a test email that says what went wrong.
- **Who saw what (server):** each person can see when someone else downloaded their things, never what was in it.
- **Sign in to the web page with a passkey or Pocket ID:** add a passkey (a fingerprint, your face, a phone or a security key) in Settings › Privacy and security, or link your account on the household's own Pocket ID. Only admins get in either way.
- **Settings has Household and Email cards** on the web page, and setting up a new server asks for the household's region.
- **Safety reset (server):** one step stops all of a person's sharing and signs out their other phones, deleting nothing.
- **Emergency access (server, nobody by default):** name who may reach your things if something happens to you, and how long they wait; you're told when they ask, and can say no.
- **No set-up steps for the data folder:** compose.yaml now keeps the data in Docker volumes, so a new server starts first time. A folder of your own still works; if it isn't the server's, the log says exactly what to run.
- **The data key lives apart from the data:** a new server makes it in its own place, and set-up and Settings say where, so you can keep a copy somewhere safe.
- **The release image has no test fixtures in it at all.**
- **A brake on mass deletes:** a phone that deletes more than half of something at once (50 or more) is stopped on the server, and nothing goes until someone says go ahead. Admins can also bring back everything one person's phones deleted, on Recently deleted.
- **A home server with its own certificate (server):** give its fingerprint with the addresses, and new QR codes carry it so phones can trust it.
- **Plainer limits:** Safety reset says it doesn't stop an admin, and Who saw what says it can't see someone opening the server's files directly.
- **Your privacy, in the app:** Settings › Privacy and security has a Plenty Connect card: your role, who can see your things, who saw what, emergency access, where your data lives, Download everything and Safety reset.
- **Big deletes wait for you in the app too:** Home's Needs you and Recently deleted show what the server is holding, and you say Go ahead or Keep them.
- **What's new** shows after an update, and About › What's new lists every version.
- **Home's health card and the server's storage:** admins see the server's health on Home, with a light while phones sync instantly, and the Server tab shows how full the disk is.
- **The household's defaults** (time format, units, theme and the rest) apply when you join, wherever you haven't chosen your own.
- **Shortcuts on a person's page** (Add device, Download, Rename) **and a device's** (Rename, Disconnect).

Server and app 0.36.0.
