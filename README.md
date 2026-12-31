# bongodex | desktop

Optional companion app for [bongodex](https://bongodex.com), the collection tracker for Bongo Cat.
It connects the game on your PC with your bongodex account. Windows only for now.

bongodex is a community project. It is not affiliated with Irox Games or Valve.

## Download

Download the [latest version](https://github.com/memorstx/bongodex-desktop/releases/latest/download/bongodex-desktop.zip), open
the .zip and run the installer inside. The app is in beta, so your
bongodex account needs an invitation to connect.

## What it reads

| Data | Where it comes from |
| --- | --- |
| Equipped skin, hat and bongos | `HKCU\Software\Irox Games\BongoCat`, `EQUIPPED_ITEMS_*` |
| Equipped emojis | `EQUIPPED_EMOTES_*` |
| Favorites | `Favorite_*` |
| Presets | `PRESETS` |
| UI theme | `UI_THEME` |
| All your taps and the ones you have spent | the Bongo Cat statistics that Steam keeps in `appcache\stats` |
| Whether the game is open | the list of running processes |
| Which Steam account is in use | `HKCU\Software\Valve\Steam\ActiveProcess`, `ActiveUser` |
| Your computer's name | the system settings |
| Whether you are at the computer | the time since the last input, as reported by Windows |

With that, it adds up how long the game is open, how long you are active or away
(5 minutes without input), how long you wear each set, and how long each
emoji and UI theme is in use. It also counts your active time in each hour of the day, how many times you play, your
longest session and how many times you change your set.

It never reads which keys you press, your screen, your personal files, or any other value of the game's
settings and statistics, such as lobbies or other players.

## Several Steam accounts

Each Steam account connects to its own bongodex account. When Steam changes to an account that isn't connected, the app
pauses and offers to connect it. When you go back, the first one continues on its own. The Steam ID in use never leaves your PC.
If the app can't tell which Steam account is in use, it doesn't record.

## What it sends

Your data goes only to `https://bongodex.com`, and only after you connect your account:

- the data above, added up by day, with your time zone
- a random installation ID, the platform, the app version and an error code if the settings can't be read
- your computer's name, so that you recognize it in your account, and whether the app is open. Only you see the name

The installation ID, platform and version are also sent when you press "Get started", before you connect.
[`core/src/api.rs`](core/src/api.rs) contains every request the app makes to bongodex.

We use this data to improve your experience and to create statistics and personalized content in
bongodex. Read the [privacy notice](https://bongodex.com/privacy/desktop?lang=en).

bongodex keeps the presets and favorites that you remove from the game, with the dates, as a backup.

You can disconnect the app from its settings. To also delete what it sent, go to
[bongodex.com/desktop](https://bongodex.com/desktop): your Bongo Cat items and your bongodex account stay the same. Until it is sent, the data stays in
`%LOCALAPPDATA%\com.bongodex.desktop`.

## Opening with Windows

The app opens with Windows, next to the clock, once an account is connected. You can turn it off in Windows Settings, under
**Apps > Startup**, and the app leaves it off. To turn it on again, use that same switch or, in
the copy from GitHub, the app's settings.

## Updates

From version 0.1.3, the app looks for new versions in this repository's releases when it starts and every hour, and installs them
while its window is closed. GitHub receives your IP address, as with any download, but none of the data above. The app
rejects any update that isn't signed with the bongodex key. See [`app/src/updates.rs`](app/src/updates.rs).

The copy from the Microsoft Store doesn't do this: the Store updates it.

## Structure

- `core`: reads the game, adds up time and talks to bongodex. No window code.
- `app`: the window, the icon next to the clock and startup, with [Tauri](https://tauri.app).
- `ui`: the window's pages, in plain HTML, CSS and JavaScript.
- `store`: the Microsoft Store package and the text and images of its page.

## Languages

The app is in English for now. To add a language, translate the copy in [`ui/text.js`](ui/text.js) and list it in
[`app/src/text.rs`](app/src/text.rs). The app follows the system's language when it is available.

## Development

You need [Rust](https://rustup.rs) and Node.js.

```sh
cargo test                                        # core tests
cd app && npx @tauri-apps/cli@2.13.1 dev          # run the app
cd app && npx @tauri-apps/cli@2.13.1 build        # create the installer
```

To publish a version, raise it in `Cargo.toml`, push it to `main` and run the **Release** workflow. It needs the private
signing key in the `TAURI_SIGNING_PRIVATE_KEY` secret. Never commit that key: installed copies only accept updates
signed with it.

### Microsoft Store

On Windows, with the Windows SDK installed:

```powershell
.\store\build.ps1            # create the package in target\store
.\store\build.ps1 -Install   # also install it on this PC, with Developer Mode on
```

`store/identity.json` holds the values from the app's **Product identity** page in Partner Center. The Store rejects a package
with any others. The package isn't signed: the
Store signs it. The **Microsoft Store** workflow creates the package and tests it.

To send a new version, run that workflow from `main` and tick **Enviar esta versión a Microsoft Store**. Microsoft reviews it
before it reaches people. It needs these repository secrets: `AZURE_AD_TENANT_ID`, `AZURE_AD_APPLICATION_CLIENT_ID`,
`AZURE_AD_APPLICATION_SECRET` (it expires, so renew it) and `SELLER_ID`. A submission replaces any draft open in Partner Center.

Set `BONGODEX_ORIGIN` when compiling to use another server.
