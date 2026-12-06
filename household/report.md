# Household check: org.plentysoftware.connect.debug

## Problems

- Nothing happened after tapping **Settings > Plenty Connect > Sync now**
- Nothing happened after tapping **Settings > Plenty Connect > Encrypted link, On**
Screen: normal, 1080x2400


## light


![light: first open 1](shots/001-light-first-open-1.png)  
light: first open 1

![light: first open 2](shots/002-light-first-open-2.png)  
light: first open 2

![light: first open 3](shots/003-light-first-open-3.png)  
light: first open 3

![light: first open 4](shots/004-light-first-open-4.png)  
light: first open 4

![light: first open 5](shots/005-light-first-open-5.png)  
light: first open 5

![light: joining the household](shots/006-light-joining-the-household.png)  
light: joining the household

![light: joined](shots/007-light-joined.png)  
light: joined

- joined the test household (light)

![light (joined): first open 1](shots/008-light-joined-first-open-1.png)  
light (joined): first open 1

![light: main screen](shots/009-light-main-screen.png)  
light: main screen

![light: settings](shots/010-light-settings.png)  
light: settings

![Settings > Plenty Connect](shots/011-settings-plenty-connect.png)  
Settings > Plenty Connect

- Settings > Plenty Connect: opened a new screen or dialog

- Settings > Plenty Connect > Sync now: **nothing happened**

![Settings > Plenty Connect > Sync in the background, Every 15 minutes](shots/012-settings-plenty-connect-sync-in-the-background-every-15-minu.png)  
Settings > Plenty Connect > Sync in the background, Every 15 minutes

- Settings > Plenty Connect > Sync in the background, Every 15 minutes: opened a new screen or dialog

![Settings > Plenty Connect > About Sync in the background](shots/013-settings-plenty-connect-about-sync-in-the-background.png)  
Settings > Plenty Connect > About Sync in the background

- Settings > Plenty Connect > About Sync in the background: opened a new screen or dialog

- Settings > Plenty Connect > Encrypted link, On: **nothing happened**

![Settings > Plenty Connect > About Encrypted link](shots/014-settings-plenty-connect-about-encrypted-link.png)  
Settings > Plenty Connect > About Encrypted link

- Settings > Plenty Connect > About Encrypted link: opened a new screen or dialog

![Settings > Run the server](shots/015-settings-run-the-server.png)  
Settings > Run the server

- Settings > Run the server: opened a new screen or dialog

![Settings > Run the server > People, 2](shots/016-settings-run-the-server-people-2.png)  
Settings > Run the server > People, 2

- Settings > Run the server > People, 2: opened a new screen or dialog

![Settings > Run the server > Devices, 3](shots/017-settings-run-the-server-devices-3.png)  
Settings > Run the server > Devices, 3

- Settings > Run the server > Devices, 3: opened a new screen or dialog

![Settings > Run the server > Add a device](shots/018-settings-run-the-server-add-a-device.png)  
Settings > Run the server > Add a device

- Settings > Run the server > Add a device: opened a new screen or dialog

![Settings > Run the server > About Add a device](shots/019-settings-run-the-server-about-add-a-device.png)  
Settings > Run the server > About Add a device

- Settings > Run the server > About Add a device: opened a new screen or dialog

![Settings > Run the server > Calendars](shots/020-settings-run-the-server-calendars.png)  
Settings > Run the server > Calendars

- Settings > Run the server > Calendars: opened a new screen or dialog

![Settings > Run the server > Calendar links](shots/021-settings-run-the-server-calendar-links.png)  
Settings > Run the server > Calendar links

- Settings > Run the server > Calendar links: opened a new screen or dialog

![Settings > Run the server > Notes](shots/022-settings-run-the-server-notes.png)  
Settings > Run the server > Notes

- Settings > Run the server > Notes: opened a new screen or dialog

![Settings > Run the server > To-do lists](shots/023-settings-run-the-server-to-do-lists.png)  
Settings > Run the server > To-do lists

- Settings > Run the server > To-do lists: opened a new screen or dialog

![Settings > Run the server > Family contacts](shots/024-settings-run-the-server-family-contacts.png)  
Settings > Run the server > Family contacts

- Settings > Run the server > Family contacts: opened a new screen or dialog

![Settings > Run the server > Home Assistant](shots/025-settings-run-the-server-home-assistant.png)  
Settings > Run the server > Home Assistant

- Settings > Run the server > Home Assistant: opened a new screen or dialog

![Settings > Run the server > Music](shots/026-settings-run-the-server-music.png)  
Settings > Run the server > Music

- Settings > Run the server > Music: opened a new screen or dialog

![Settings > Run the server > Update server, Up to date (0.20.0)](shots/027-settings-run-the-server-update-server-up-to-date-0-20-0.png)  
Settings > Run the server > Update server, Up to date (0.20.0)

- Settings > Run the server > Update server, Up to date (0.20.0): opened a new screen or dialog

![Settings > Run the server > About Update server](shots/028-settings-run-the-server-about-update-server.png)  
Settings > Run the server > About Update server

- Settings > Run the server > About Update server: opened a new screen or dialog

![Settings > Run the server > Two-step sign-in (recommended)](shots/029-settings-run-the-server-two-step-sign-in-recommended.png)  
Settings > Run the server > Two-step sign-in (recommended)

- Settings > Run the server > Two-step sign-in (recommended): opened a new screen or dialog
# The test household

- Declan (admin): the app on the emulator joins as him.
- Sam: shares a calendar (Sam's footy), a note (Holiday ideas) and a list (Camping gear) with Declan, can edit;
  keeps a diary note and a text to himself (Declan must not see them).
- The household: Family calendar (with Dinner at Nan's), School terms (a calendar link, from the server),
  Groceries list, a Wi-Fi note (view only), Aunty May (a family contact), a library card in Wallet.
- Declan's old phone (removed from the server): one of each thing for every app, "From your old phone (…)". They must come back.
- Declan's work phone (still on the server): one of each, "From your other phone (…)". They stay that phone's.
- Recordings (with their audio): from the old phone, a plain one, a WAV meeting with a description, transcript and markers, a FLAC
  song idea and a 41 MB WAV lecture (sent in pieces); one from the work phone; and "Sam's voice memo" shared with Declan, view only.
- Recipes: a meal on the plan with each recipe. Warranty: a warranty. Plants: a home with a plant in it. Files: Declan's settings with two clouds, from the old phone.
- Talk: a contact, a call and a text from each phone (and the same for Contacts, Phone and Messages on their own).

## Server log
```
plenty-connect: not set up yet. Open the web page and use this setup code: TEST-HOUS-EHLD
Plenty Connect 0.20.0 on port 8787, data in /tmp/household-QSYd0X
```
