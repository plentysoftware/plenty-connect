**Plenty Connect 0.34.0 (beta): Code Scanner, News, Health, Find and Refuel sync through your server**

Five more Plenty apps can now sync through your household's server. Every other app keeps syncing exactly as before.

**The server**

- **Plenty Code Scanner:** scanned and made codes, folders, styles and count lists, private unless you share them. A phone can pass a Home Assistant tag on to Home Assistant, but only once an admin ticks **Allow tag scans** on the Home Assistant page.
- **Plenty News:** feeds and folders (a feed is shared the way its folder is), with what you've read, liked and saved, your history and how Today looks always kept to yourself. A feed's login is sealed on the phone, so the server can't read it. Download data has your feeds as an OPML file too.
- **Plenty Health:** food, water, workouts, sleep, weight, fasts and goals, and the cycle if you choose to sync it. All of it is private to each person: it can't be shared with anyone, even in the household.
- **Plenty Find:** where the family is, places, drives and alerts. Each person chooses who sees what, and the server applies that before anything reaches anyone else. A **share-for-a-while link** shows where you are on a plain page until it ends by itself. Person photos, Home Assistant's home or away for the people an admin ticks, and old history cleared each night by each person's own Keep setting.
- **Country maps** for Find and Refuel: anyone can ask for their country's map; the server gets it once and every phone in the house reads it from there. An admin can remove one on the web page.
- **Plenty Refuel:** cars, saved places, discounts, alerts and fill-ups, private unless shared (a family car can be shared). **Fuel prices and chargers:** an admin adds each state's key once, on the web page or in the Plenty Connect app (step-by-step for each state), and the server fetches prices and chargers for every phone in the house. Keys never leave the server, and nothing is fetched until an admin turns a state on. Optional Home Assistant sensors for the cheapest fuel near home or work.
- **The web page** lists each of these apps with its phones and Download data, and never shows what's in them.

**The app**

- News, Health and Find in the Apps list with their own icons, and Refuel's **Prices and chargers** page for admins.

**Before you update:** copy your `data` folder first. To go back, change the image to `ghcr.io/plentysoftware/plenty-connect:0.33` (or `:0.32`, `:0.31`, `:0.30`) and restart. These apps' records stay in the data folder; an older server just won't sync them. Refuel's prices are kept in their own file (`refuel.db`), which an older server leaves alone.

Server and app: 0.34.0.
