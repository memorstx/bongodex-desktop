# Microsoft Store listing

Copy each part into the matching field in Partner Center. Images are in this folder.

| Field | Value |
| --- | --- |
| Name | bongodex desktop |
| Price | Free |
| Category | Utilities & tools |
| Privacy policy | https://bongodex.com/privacy/desktop |
| Website | https://bongodex.com |
| Audience | Public |
| Discoverability during the beta | Available but not discoverable: direct link only |
| Store logo, 300 x 300 | `logo-300.png` |
| Screenshots | `1-welcome.png`, `2-connect.png`, `3-connected.png` |

Never use Bongo Cat's name in the title, or its art, logo or item icons in the images. It belongs to Irox Games.
The description has to start with what the app needs (policy 10.2.4).

## English

**Short description**

Your Bongo Cat time, sets and presets, on your bongodex profile.

**Description**

Requires the game Bongo Cat on Steam and a bongodex account. bongodex desktop is in beta: your account needs an invitation to connect.

Your cat has a story. bongodex desktop connects the game on your PC with your bongodex account and builds a profile that is truly yours.

Connect it once, and it runs quietly next to the clock while you play.

bongodex is a community project made by fans. It is not affiliated with, endorsed by or sponsored by Irox Games or Valve. Bongo Cat and Steam belong to their respective owners.

**Features**

- See how long you play and which sets you wear the most
- Keep a backup of your presets and favorites
- Use several Steam accounts without mixing them
- Recognize each of your PCs by its name in your account. Only you see it
- Keep your total and spent taps in your account
- Never reads which keys you press, your screen or your personal files

**Keywords**

bongodex, collection, tracker, companion, stats

## Español

**Descripción corta**

Tu tiempo, tus sets y tus presets de Bongo Cat, en tu perfil de bongodex.

**Descripción**

Requiere el juego Bongo Cat en Steam y una cuenta de bongodex. bongodex desktop está en beta: tu cuenta necesita una invitación para conectarse. Por ahora, la app está en inglés.

Tu gato tiene una historia. bongodex desktop conecta el juego de tu PC con tu cuenta de bongodex y crea un perfil hecho a tu medida.

Conéctala una vez y te acompaña junto al reloj mientras juegas.

bongodex es un proyecto de la comunidad hecho por fans. No está afiliado, avalado ni patrocinado por Irox Games ni Valve. Bongo Cat y Steam pertenecen a sus respectivos dueños.

**Características**

- Mira cuánto juegas y qué sets usas más
- Guarda un respaldo de tus presets y favoritos
- Usa varias cuentas de Steam sin mezclarlas
- Reconoce cada una de tus PC por su nombre en tu cuenta. Solo tú lo ves
- Guarda en tu cuenta tus taps totales y gastados
- Nunca lee qué teclas pulsas, tu pantalla ni tus archivos personales

**Palabras clave**

bongodex, colección, tracker, estadísticas

## Why the app needs runFullTrust

bongodex desktop is a Win32 app built with Tauri. It reads the settings that the game Bongo Cat keeps in HKEY_CURRENT_USER and the game's statistics that Steam keeps in its own folder, checks whether the game is running, and stays in the notification area. These need a full trust desktop app. It installs no drivers or services, and it does not need administrator rights.

## Notes for certification

Replace the parts in capitals. Never commit the password.

> The app connects to an account on bongodex.com, where people sign in with Steam. This demo account is already invited to the beta. Steam user: USER. Password: PASSWORD. Steam Guard is off.
>
> 1. Open the app and select Get started. Your browser opens bongodex.com.
> 2. Sign in through Steam with the demo account, check that the code matches and select Connect.
> 3. The app shows that it is connected. Select Finish. It stays next to the clock.
>
> The game Bongo Cat (free on Steam) is only needed to record play time. Connecting works without it. If Steam is open on the test PC, it must use the demo account.
>
> The app is a fan-made companion, not affiliated with Irox Games or Valve. The Store copy updates only through the Store.
