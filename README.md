# bongodex | desktop

Optional companion app for [bongodex](https://bongodex.com), the collection tracker for Bongo Cat.
It connects the game on your PC with your bongodex account. Windows only for now.

bongodex is a community project. It is not affiliated with Irox Games or Valve.

## Download

Get the installer from [Releases](https://github.com/memorstx/bongodex-desktop/releases). The app is in beta, so your
bongodex account needs an invitation to connect.

## What it reads

| Data | Where it comes from |
| --- | --- |
| Equipped skin, hat and bongos | `HKCU\Software\Irox Games\BongoCat`, `EQUIPPED_ITEMS_*` |
| Equipped emojis | `EQUIPPED_EMOTES_*` |
| Favorites | `Favorite_*` |
| Presets | `PRESETS` |
| UI theme | `UI_THEME` |
| Whether the game is open | the list of running processes |
| Whether you are at the computer | the time since the last input, as reported by Windows |

With that, it adds up how long the game is open, how long you are active or away
(5 minutes without input), and how long you wear each set.

It never reads which keys you press, your screen, your files, or any other value of the game's
settings, such as lobbies or other players.

## What it sends

Only to `https://bongodex.com`, and only after you connect your account:

- the data above, added up by day, with your time zone
- a random installation ID, the platform, the app version and an error code if the settings can't be read

The installation ID, platform and version are also sent when you press "Get started", before you connect.
[`core/src/api.rs`](core/src/api.rs) contains every request the app makes.

We use this data to improve your experience and to create statistics and personalized content in
bongodex. Read the [privacy notice](https://bongodex.com/privacy/desktop?lang=en).

You can disconnect the app from its settings. To also delete what it sent, go to
[bongodex.com/desktop](https://bongodex.com/desktop): your Bongo Cat items and your bongodex account stay the same. Until it is sent, the data stays in
`%LOCALAPPDATA%\com.bongodex.desktop`.

## Structure

- `core`: reads the game, adds up time and talks to bongodex. No window code.
- `app`: the window, the icon next to the clock and startup, with [Tauri](https://tauri.app).
- `ui`: the window's pages, in plain HTML, CSS and JavaScript.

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

Set `BONGODEX_ORIGIN` when compiling to use another server.
