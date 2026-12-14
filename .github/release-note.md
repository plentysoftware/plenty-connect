**Plenty Connect 0.31.0 (beta): ready for the family's new apps**

One server update with everything the rebuilt Plenty apps need. Apps you haven't updated keep syncing exactly as before.

**The server**

- **Storage per person:** everyone gets 20 GB on the server to start (their things, pictures, recordings and phone backups). An admin can change one person's room on the web page: People › the person › Storage on the server › Change. 0 means no limit.
- **Backups of any size:** phones can now keep a backup of any size on the server. It's sent in parts and counted once. The newest 10 for each app are kept, as before.
- **Plenty Calendar's saved shifts:** kept on the server, only ever yours, and in Download data. Older Calendar versions never see them.
- **Plenty Music:** a request now says when it's ready to play, once Lidarr has every track of it.
- **Plenty Warranty:** receipts kept on their own are in Download data, with their files.

**The app**

- The family's new look: a lighter highlight on the bottom tabs, grey section titles, and the app's icon at the top of Settings.
- **Plenty Software** at the bottom of Settings › Help and About opens plentysoftware.org, to find the other Plenty apps.
- Screenshots are off to start with, to keep your household private. The first time you try one, the app asks whether to allow them.

**Before you update:** copy your `data` folder first. To go back, change the image to `ghcr.io/plentysoftware/plenty-connect:0.30` and restart. Backups kept by a 0.31.0 phone as a file can't be read by 0.30; everything else reads as before.

Server and app: 0.31.0.
