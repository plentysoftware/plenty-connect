**Plenty Connect 0.33.0 (beta): Plenty Bookmarks syncs through your server**

Plenty Bookmarks can now sync through your household's server, and a shared folder can have its own public page and RSS feed. Every other app keeps syncing exactly as before.

**The server**

- **Plenty Bookmarks:** links, folders, the reading list and where you're up to, page copies, rules and smart folders are kept on the server. A link is shared the way its folder is, and a folder inside a shared folder follows it.
- **Always your own:** your reading list, favourites, rules and smart folders stay private, even in a shared folder.
- **Locked folders** are sealed on the phone before they're sent: the server keeps them but can't read them, and they can't be shared or made public.
- **Public folders:** a shared folder can have a read-only public link: a plain page with the household's name and an RSS feed of its newest 50 links (titles, addresses, sites, tags and dates; never notes or page copies). Making a new link stops the old one.
- **The web page** lists Bookmarks with its phones and Download data.

**The app**

- Bookmarks in the Apps list, with its own icon.

**Before you update:** copy your `data` folder first. To go back, change the image to `ghcr.io/plentysoftware/plenty-connect:0.32` (or `:0.31`, `:0.30`) and restart. Bookmarks' records stay in the data folder; an older server just won't sync them.

Server and app: 0.33.0.
