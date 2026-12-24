# DDR World Universal Modpack

A free, open-source mod pack for **DanceDanceRevolution World**. It adds an in-game mod menu, a computer opponent for solo versus play, the 3D background stages and dancers World removed (with optional cel shading), practice tools, a deterministic sound-card-locked music clock that removes the game's play-to-play timing jitter, per-song timing correction, playback speed control, visual customization, quality-of-life fixes, and much more — all rendered through the game's own UI, with no changes to your game files.

Everything ships as a single hook DLL loaded by [spice2x](https://spice2x.github.io/). Install it, press **0** three times on a pinpad, and start toggling.

This modpack is also **datecode-agnostic**! Through memory scanning and pattern matching techniques, we dynamically find every patch site during runtime. No need to hex edit your data, just drop into any stock installation.

![Header Image 1](screenshots/hero_1.png)
![Header Image 2](screenshots/hero_2.png)
![Header Image 3](screenshots/hero_3.png)
![Header Image 3](screenshots/hero_4.png)

## Compatibility — Read This First

- **This modpack is for DDR World 64-bit (MDX-003) data only.** 32-bit builds of DDR are **not** supported, and there are no plans in place to support 32-bit builds.
- **2026 game builds are thoroughly tested.** 2025 builds may have instabilities and have not been fully tested across every feature (though plenty have been tested on older builds) — if you hit a problem, please file a bug report and **attach your `log.txt`** so we can triage it.
- Runs on Windows and on macOS/Linux under CrossOver/Wine (see [Playing on macOS / Linux](#playing-on-macos--linux-crossoverwine)).

## Installation

1. Download the latest release (or [build from source](#for-developers)).
2. Copy these into your game folder (the folder containing `spice64.exe`):
   - `ddr_world_hook.dll`
   - the `data_mods/` folder (textures and assets many mods need)
   - `ddr_world_hook_packs.json` (the list of [optional dancer and stage packs](#optional-dancer-and-stage-packs) this release offers; only the updater reads it)
   - `mod-config.json` (a ready-to-go default configuration)
   - `judgement_offsets.csv` (optional but recommended — a community-sourced sync list for ~1,440 songs)
   - `ddr_world_hook_updater.exe` (optional — keeps all of the above current automatically; see [Automatic updates](#automatic-updates))
   - `ddr_world_hook_prep.exe` (only if you use StepMania packs — indexes them before the game starts; see [StepMania Packs](#stepmania-packs))
3. Add the hook to your spice2x launch options: `-z ddr_world_hook.dll` (in `gamestart.bat` as a new parameter to `spice2x.exe`).
4. Launch the game. You'll see a splash message in the top-left confirming the modpack loaded.
5. **First boot only:** if a red warning appears telling you to reboot, restart the game once — the modpack builds its menu textures on first launch.

That's it. Everything is enabled with sensible defaults out of the box.

### Automatic updates

The release zip ships a small updater, `ddr_world_hook_updater.exe`. Run it from `gamestart.bat` on the line **before** spice2x and every launch checks GitHub for a newer release and installs it before the game starts:

```bat
@echo off
cd /d %~dp0
ddr_world_hook_updater.exe
ddr_world_hook_prep.exe
start spice64.exe -ddr -modules modules -z ddr_world_hook.dll
```

Just the bare exe names — a plain `.exe` call blocks the batch file until the program has finished, so the game never starts mid-update or mid-index. (The `ddr_world_hook_prep.exe` line is only needed if you use [StepMania Packs](#stepmania-packs); it takes about a second when nothing changed.) What the updater does:

- **Checks** the latest release on GitHub. Offline, or any other failure ⇒ game starts with what you have.
- **Installs** the new `ddr_world_hook.dll`, `data_mods/`, `README.md` and the updater itself.
- **Merges** your `mod-config.json`: every value you have set stays exactly as it is.
- **Merges** your `judgement_offsets.csv`: every offset you set is kept; blank cells are filled from the community list and songs you don't have yet are appended.
- **Backs up** everything it replaces or removes in `.ddr_world_hook_updater/backup/` (last update only) and writes `ddr_world_hook_updater.log` in the game folder. If an update fails half-way (even a power cut), the next run restores the previous state first and then tries again.
- **Offers the optional dancer and stage packs** — see [Optional dancer and stage packs](#optional-dancer-and-stage-packs) below.

#### Optional dancer and stage packs

The Background Dancers mod can use dancers and stages ported from other DDR releases — 3rdMIX through X2, the Ultramix / Universe / Hottest Party console games, and more. They are about 1 GB to download and 3.4 GB on disk in total, so they are **not** part of the release zip. Each source is a separate **pack**, and you choose which ones you want:

- **Every time the updater runs** it prints how many packs you have and waits 5 seconds: `Press Enter to choose packs ... starting the game in 5 seconds`. Do nothing and the game starts. Press Enter and a checklist opens: type the numbers of the packs you want (`1 2 3`, `16-20`, `d` for all dancers, `s` for all stages, `a` for everything, `n` for nothing), press Enter to apply, and the updater downloads them. Tick `f` to also get packs that later releases add.
- **No keyboard on the cabinet?** `ddr_world_hook_updater.exe --packs-install all` (or `none`, or a comma-separated list of ids from `--packs-list`) sets the choice without the checklist; or choose once on another machine and copy `ddr_world_hook_updater.packs.json` over — it is a small, hand-editable file in the game folder.
- **After that the updater keeps your packs current.** When a release changes a pack you selected, it downloads the new revision; if files of a selected pack go missing or change size, it downloads the pack again.
- **Deselecting a pack** removes the files it installed.
- **Installing by hand:** every pack is a zip on the [packs page](https://github.com/skogaby/ddr-world-universal-modpack-assets/releases/tag/packs); unzip the ones you want into the game folder. The updater recognises them afterwards.


### The Mod Menu

Press **0 three times** on either pinpad to open the in-game mod menu. Navigate with the cabinet menu buttons, and use **1**/**3** to switch tabs (with [Touch Controls](#touch-controls) on you can also hold either top corner of the screen for a second to open it, and tap through it):

- **MODS** — Turn any mod on or off, live during runtime (for the most part; a handful will require reboots)
- **GLOBAL SETTINGS** — Cabinet-wide settings that affect all players on the machine (timing offsets, FPS target, restart delay, things like that)
- **PLAYER SETTINGS** — Per-player settings that can be configured on each cabinet side individually. **This is a mirror of the injected in-game custom options, though this can be configured in `mod-config.json`**.
- **APPEARANCE** — 12 menu themes with animated backgrounds

![Menu Image 1](screenshots/menu_1.png)
![Menu Image 2](screenshots/menu_2.png)

Per-player options (autoplay, the versus bot, assist tick, song speed, styling, cosmetics, etc.) also live in the game's **own options menu** on a new **MODPACK** tab, right alongside the stock options — and they follow your player profile.

![Menu Image 3](screenshots/menu_3.png)

### Pinpad Hotkeys

With the full suite enabled, the cabinet pinpads double as a hotkey panel — no extra hardware needed:

<p align="center"><img src="screenshots/key_legend.svg" alt="Pinpad hotkey legend: 7 rewind, 9 fast forward, 4 set loop start, 5 clear loop markers, 6 set loop end, 1 quick restart, 3 quick exit, 0 pressed three times opens the mod menu; 9 pressed three times at song select logs out" width="560"></p>

## Highlights

### Versus Bot — Play 2-Player Against a CPU or Your Target Score
Playing alone? Turn on **BOT OPPONENT (1P ONLY)** in the options menu, pick a **BOT LEVEL** from `Level 1` to `Level 10`, and the next song becomes a two-player VERSUS session: a computer opponent takes the empty pad and plays your exact chart, at your speed and lane options. The level is real skill, not a score multiplier — the bot rushes and drags like a person, so its judgements and FAST/SLOW look human. A level-10 bot full-combos almost every chart and gets a Marvelous Full Combo about one song in ten; a level-1 bot scatters Greats, Goods and Misses and fails now and then. Quick restart gives it a fresh run.

One step past `Level 10` is **TARGET SCORE**: the bot replays whatever your pacemaker is pointed at — your own best, a rival, the world record — step for step, under that player's name with a **TARGET BOT** tag so a screenshot never passes for their real play. Charts without a target score fall back to a `Level 10` opponent. The bot's score is never saved or sent to the server; your own side saves exactly as usual.

![Versus Bot](screenshots/versus_bot.png)

### Background Dancer Revival
DDR World removed the 3D dancers and stages every earlier DDR showed behind the arrows — this mod puts them back. On every song a random stage and random dancer(s) perform the DDR A3 choreography, filmed by the stage's own camera cuts, just as A3 sequenced them. **LIGHTING STYLE** (mod menu, `GLOBAL SETTINGS` → `BACKGROUND DANCERS`) keeps the flat stock look or adds **SMOOTH SHADING** or **CEL SHADING** — the two-band toon shading of *Dancing Stage Unleashed* / DDR ULTRAMIX (Xbox), reproduced from that game's own shaders — and **SCENE OUTLINES** draws that game's black ink outline around every dancer and prop. The rest of the Lighting Style options are various character shaders ported from the DDR Universe series.

Songs with a background movie get a **BACKGROUND MOVIES** choice in the same section: **STAGE SCREENS** (the default, DDR A3's look — the movie plays on the stage's own video screens; stages without screens show it as a thumbnail), **THUMBNAIL** (the movie in its small window over the stage), **FULLSCREEN (NO STAGE)** (DDR 5th Mix style — the movie fills the screen behind the dancers), **MOVIE ONLY (NO DANCERS)** (the stock World look while a movie plays) or **OFF** (no movie; the stage plays as on any other song). Your VIDEO SIZE setting still decides whether movies play at all, and is never changed.

![Background Dancers, cel shading with outlines](screenshots/background_dancers.png)

### Custom Background Dancers and Stages
The cast is not limited to Konami's. Any character or stage built with the repo's Blender add-on (`tools/blender_ddr_addon/`) — or ripped from another game and ported with its playbook — can join the rotation: drop the add-on's exported folder into `data_mods/custom_models/`, inside a folder named after the character or stage, and it is treated exactly like the stock content — random picks, its own entry in the BACKGROUND DANCER / BACKGROUND STAGE rows, and a live 3D preview. The dancers and stages ported from other DDR releases are installed the same way, by the updater: see [Optional dancer and stage packs](#optional-dancer-and-stage-packs).

With dozens of custom models one list gets long, so the folders can be grouped one level up into **sources**: `data_mods/custom_models/dancers/DDR STRIKE/Akira1/pl_…/` makes `DDR STRIKE` a **DANCER SOURCE** (likewise `stages/<Source>/<Stage>/mapset_…/` a **STAGE SOURCE**). Whenever at least one source exists the options menu shows a DANCER SOURCE / STAGE SOURCE row — `RANDOM`, `STOCK` (Konami's own), then every source — directly above the BACKGROUND DANCER / BACKGROUND STAGE row, which then lists only that source's models and remembers your last pick per source. Source `RANDOM` hides the model row and draws from everything, as before; a specific source with the model on `RANDOM` draws within that source (still honouring the video-screen rule for movie songs where the source allows it).

![Custom Dancer Selection](screenshots/custom_dancer_selection.png)
![Custom Dancers and Stages](screenshots/custom_dancers.png)

### DDR SELECTION
DDR A3's DDR SELECTION is back, and extended. Set **DDR SELECTION** in the options menu (or the mod menu's `PLAYER SETTINGS`) and every song plays with the gameplay screen of an earlier DDR — judgement words, combo, life gauge, score, READY!, the stage panel, the CLEARED / FAILED banner, even the announcer — all from files your World install already has. Choose one of A3's five eras (**1stMIX-5thMIX**, **MAX-EXTREME**, **SuperNOVA 1-2**, **X-X3 vs 2ndMIX**, **2013-2014**), **DDR A**, or DDR A3's own **DDR A3 (White)** / **DDR A3 (Gold)** — or **AUTO**, which gives each song the look of the version it first appeared in (A20 to A3 songs get DDR A3, Gold on a gold cabinet; World songs stay stock). P1's pick applies to the whole cabinet, and courses stay stock.

![DDR Selection 1](screenshots/ddr_selection_1.png)
![DDR Selection 2](screenshots/ddr_selection_2.png)

### Song Playback Speed
Play any song at **25%–175%** speed, with everything in sync — audio (pitch-preserved, or classic vinyl-style if you prefer), arrows, judging, even the background video if you opt in. Song-select previews follow your speed setting too, so you can dial it in by ear. Practice hard charts slow; push past 100% for a challenge. Scores at non-100% speeds are never submitted, so your records stay honest.

### Training Mode
Now you can grind and practice songs on a real cabinet, without resorting to StepMania conversions! Turn on **LOOP SONG**, set a start and end point (the SONG START/END TIME rows appear under it, or press **4**/**6** mid-song), and grind the section; scrub backward/forward any time with **7**/**9** — with a chart timeline HUD showing exactly where you are. You can't fail out while LOOP SONG is on: the life gauge bottoms out just above empty and keeps refilling as you play (LIFE4/RISKY holds your last life), and it resets at the next pass or scrub. Sections only exist as loops: with LOOP SONG off, the 4/5/6 marker keys are inert and the timeline shows just your position. Scrubbing keeps that run's score from being submitted; with LOOP SONG off, a quick restart (**1**) clears that, so a full run from the top counts again. All training hotkeys wait for the READY banner to clear.

### Gameplay Timing Fixes
Ever felt the same song judge a few milliseconds early one credit and late the next, so no offset setting ever quite sticks? That is the stock game, not you: its music clock starts at a slightly random point on every play, anywhere in a window of about 10 ms.

This mod locks the music clock to the sound card's real playback position, so every play starts at the same offset and never drifts — through quick restarts and Training Mode scrubs too. Judgement windows and scores don't change, and existing `SOUND OFFSET` calibrations stay valid. (To have the sound card fix only the start of each song, set `audio_clock.mode` to `"anchor"` — see the configuration table.)

### Timing Offsets + Auto-Calibration
Adjust the game's global sound/input/render timing live from the mod menu. Better yet, turn on **"Calibrate next song?"**, under the global mod settings, play one song, and the modpack measures your timing and sets the sound offset for you — StepMania AutoSync style.

### Per-Song Judgement Offsets
Not every song is synced the same. This mod gives every song its own judgement offset that follows the song wheel — and it ships **pre-seeded with community-sourced sync values for ~1,440 songs**. Adjust any song yourself from the options menu; your values follow your profile.

### S-Marvelous Judgement
A brand-new judgement tier above Marvelous: steps landed within **±12 ms** earn a violet **S-Marvelous**, with the full native treatment — its own judgement flash, combo colors, full-combo splash, a dedicated row on the results screen, its own series on the play graph, and S-MFC emblems for an all-S-Marvelous full combo (on every DDR SELECTION skin too, in its own style). It's pure presentation: to the game (and the network) an S-Marvelous is still a Marvelous, so your scores and records are completely untouched.

![S-Marvelous Gameplay](screenshots/smarv_gameplay.png)
![S-Marvelous Results 1](screenshots/smarv_results_1.png)
![S-Marvelous Results 2](screenshots/smarv_results_2.png)

### Quick Restart, Quick Fail, Quick Logout
Press **1** mid-song to instantly restart it (optionally with a countdown), **3** to bail out to song select, and triple-press **9** at song select to end your session on the spot. A quick fail skips the results screen and its score isn't submitted; turn off **Skip Results on Fast Exit** (Mods tab) to see the results screen instead, and the play is saved as an ordinary failed score. Combined with **Premium Free** (unlimited stages per credit), your cabinet becomes a practice machine.

### Online Battle — Battle Another Cabinet Over the Internet
DDR World's in-shop battle lets two cabinets play against each other, but only on the gold cabinet and only when both stand on the same network. Turn on **Online Battle** and it works on **every** cabinet, against anyone on the same server: choose **In-shop battle mode** at mode select, pick SINGLE, DOUBLE or DUO (two against two), and wait for an opponent. It is the game's own battle — each cabinet picks one of the two songs, both start together, live scores and ranks run in the middle, and the results compare at the end. No port forwarding and no VPN: the cabinet needs nothing but its normal connection to the server.

- **Play with a friend:** set the same four-digit **ROOM CODE** on both cabinets (mod menu → `GLOBAL SETTINGS`; press RIGHT and type it on the pinpad). Cabinets in a room meet only each other. Without a code you wait in the public queue, and the title and mode select screens tell you when somebody is waiting.
- **Changed your mind?** START on the waiting screen cancels, and the credit goes on as a normal game.
- **Different song lists are fine.** Songs that only one of the two cabinets has are left off the wheel.
- **Your look comes along:** background dancers, DDR SELECTION, S-Marvelous, playfield styling and your other visual options work during a battle. Whatever would change how a song plays (Autoplay, song speed, training, quick restart, Assist Tick) stays off, timers run, and Premium Free pauses until the battle is over.

The server must support it: bemani-buddy does. Both cabinets need the same game version. The mod is **off by default** and applies at the next launch. **TRANSPORT = LAN** keeps the stock network play between cabinets in one shop and only lifts the gold-cabinet restriction (matching group and side are set in the test menu, as usual).

### 2-Player BPL Mode
Playing head-to-head with a friend — or against the [Versus Bot](#versus-bot--play-2-player-against-a-cpu-or-your-target-score)? Turn on **2-Player BPL Mode** and every local 2-player versus song gets the in-shop battle HUD that's normally locked behind two LAN-linked cabinets and a matching session: a score board per player, side-by-side score-ratio gauges, live **1st / 2nd** rank badges that swap the moment the lead changes, and the running point margin between you. Spectators can read who's winning at a glance without squinting at two separate scores. It's the game's own battle UI — same art, same animations — running on ordinary versus play, so it shows whichever score type your cabinet uses (money or EX) and never touches scoring or saves. Solo, doubles and course play are unaffected.

![Single Cabinet BPL](screenshots/single_cabinet_bpl.png)

### Player Perspective + Playfield Styling
Per-player lane views: stock **OVERHEAD**, StepMania-style **HALLWAY** (true 3D perspective), or **DISTANT**. Independently scale and fade the arrows, receptors, lane dressing, combo/judgement text, and pacemaker — per player, persisted to your profile.

![Perspective](screenshots/perspective.png)

### Assist Tick
A clap sound at every arrow's exact judgement moment, mixed sample-perfectly through the game's own audio engine — the classic StepMania assist tick, with a volume control. Great for learning rhythms (scores are withheld while it's on, like autoplay). Pair it with Gameplay Timing Fixes for ticks locked to the music at sample precision.

### Power User Statistics
Live per-player stats while you play — plus an option to replace the pacemaker with your latest ms error, and a per-song CSV export of your step data. Choose **DETAILED** (current / max / mean ms error, EX loss, calories burned) or **STREAMLINED** (the last step's Δ, your largest Δ, EX loss and running judgement counts, including S-Marvelous when that mod is on), shown as a **SIDE COLUMN** beside each playfield, or as a single **BOTTOM LINE** (in place of the CREDIT / PASELI text) or **TOP LINE** along the screen edge.

Timing uses the game's own results convention: positive = FAST (early), negative = SLOW (late). The stats stay up through the results screen, and their size and position are adjustable in the mod menu's `GLOBAL SETTINGS` tab, remembered for each layout.

### WebUI Options, In-Game
All the cosmetic customizations normally locked behind Konami's web portal — appeal board, backgrounds, characters, lane skins, lane covers — selectable in-game with **live art previews** (the backgrounds even animate). Plus workout-profile settings (weight / calorie display).
![WebUI](screenshots/webui.png)

### Fast Bootup
**DDR A3-style instant bootup mod for DDR World**. This is accomplished by caching all of the data that DDR World normally analyzes from all charts during every bootup cycle. If a chart changes, the cache is updated, so the chart metadata never goes stale from an update.

### StepMania Packs
Drop StepMania packs into `stepmania/Songs/<Pack>/<Song>/`, run **`ddr_world_hook_prep.exe`** (or let `gamestart.bat` run it before every launch — see [Automatic updates](#automatic-updates) for the snippet), and play them on the cabinet — no repacking. The prep tool converts every `.sm`/`.ssc` chart to the game's own chart format, the OGG/MP3/WAV audio to the game's streaming bank format and the jacket/banner/background art to wheel thumbnails and jackets, all into a cache the game reads like stock content. 

The songs appear in a **STEPMANIA** folder in-game, with proper jackets, previews, difficulty panels, BPM readouts and native titles where the game's fonts can draw them. Mines and ITG-style `#SPEEDS`/`#SCROLLS` gimmicks are reproduced; charts with warps or negative BPMs are left out rather than mis-played. The prep tool also automatically syncs the timing for any StepMania songs you import. Scores for these songs are **never submitted** to a server. Marathon-length charts are supported too: the combo counter grows a fifth digit instead of stopping at 9999.

### StepManiaX Cabinet Support
Native support for running on StepManiaX cabinets, with no configuration needed. Stage inputs and lights, as well as emulation of DDR Gold cabinet lights, are fully supported. The touchscreen drives the game through [Touch Controls](#touch-controls), which turns on with it — including a cabinet-style pinpad with a card-in button per player.

![SMX-style touch pad](screenshots/smx_overlay.png)

### Custom Resolution
Run the game at 1080p, 1440p, 4K or any other 16:9 size, rendered natively — or, for the CRT cabinets DDR World dropped, at 640×480 4:3 (cropped or letterboxed). Pick **RESOLUTION** in the mod menu; it applies at the next launch. Off by default.

In fullscreen the size must be one your display supports (otherwise the game stays at 720p); if you ever pick one your display cannot show, set `resolution.output` back to `1280x720` in `mod-config.json`. Don't combine it with spice2x's `-forceres` / `-windowresize` options.

## Full Feature List

| Mod | What it does |
|-----|--------------|
| **Mod Menu** | In-game overlay for everything above — toggles, settings, themes. Always available (press 0×3). |
| **Song Playback Speed** | Per-player 25–175% song speed, pitch-preserved or resampled, synced previews, optional synced video. |
| **Training Mode** | Section practice: start/end bounds, looping, FF/RW scrubbing, chart timeline HUD. |
| **Timing Offsets** | Cabinet-wide sound/input/render/bomb offsets, live-editable, with one-song auto-calibration. |
| **Per-Song Judgement Offsets** | Per-song, per-player judgement offsets that follow the song wheel; community pre-seed included. |
| **Quick Restart / Fail** | Pinpad 1 = instant in-place restart (optional countdown); 3 = instant fail to song select. |
| **Quick Logout** | Triple-9 at song select (or Touch Controls' **End Session** mod-menu row) ends the session through the game's normal logout flow. |
| **Online Battle** | The game's two-cabinet battle (single, double, 2 vs. 2) on every cabinet, over the internet through a supporting server, with room codes; or on a LAN. Off by default. |
| **2-Player BPL Mode** | The in-shop battle HUD (per-player score boards, score-ratio gauges, live 1st/2nd rank badges, point margin) in ordinary local 2-player versus play — including versus-bot sessions. Display-only. |
| **Classic Difficulty Adjustment** | Double-tap pad UP/DOWN at song select to raise/lower difficulty, like every DDR before World. |
| **Premium Free** | Unlimited stages per credit (per-player toggle). |
| **Autoplay** | Perfect auto-play with an on-screen watermark; scores never submitted. |
| **Multiplayer Bot** | Solo versus against a computer opponent: BOT OPPONENT (1P ONLY) + BOT LEVEL `Level 1`–`Level 10` or **TARGET SCORE** (a step-for-step replay of your pacemaker target's ghost) per player, remembered on the cabinet only. The empty pad becomes a real second player on your exact chart and lane options, judged by the game's own judge; two lanes, two gauges, two results panes, `BOT LV<n>` name plate (Target Score: the target's own name + a TARGET BOT tag, S-Marvelous off on the replay side). Your saves and the extra-stage rule are untouched; the bot's side is never submitted. Never engages in real 2P, doubles, course or event play. |
| **DDR SELECTION** | Earlier DDRs' gameplay screens: A3's five legacy eras (1stMIX-5thMIX … 2013-2014) plus the DDR A and DDR A3 (White / Gold) screens, or AUTO by each song's version — from the stock install's own data (plus a one-time A3 import for 2013-2014's combo). On by default; nothing changes until a player picks a skin. |
| **S-Marvelous Judgement** | A display-only judgement tier above Marvelous for steps within ±12 ms: violet judgement flash, combo digits, S-MFC splash, its own results row/graph series, and S-MFC emblems. Scores are untouched — to the game (and the network) an S-Marvelous IS a Marvelous. |
| **Assist Tick** | Sample-exact clap at each arrow's judgement moment, with volume control. |
| **Player Perspective** | OVERHEAD / HALLWAY / DISTANT lane views, per player. |
| **Playfield Styling** | Arrow/receptor/lane scale and opacity, per player. |
| **Overlay Element Styling** | Combo/judgement/pacemaker scale and opacity, per player. |
| **Center Arrows (1P)** | Centers the playfield during solo play. |
| **Shader Fixes** | Anti-aliased arrow rendering (and the shader programs Player Perspective uses), plus the lit / cel-shaded / DDR Universe / outline shader variants Background Dancers' LIGHTING STYLE picks from. |
| **FPS Unlock** | Raise the display target from 60 up to 360 FPS, or cap the frame rate below 60 (e.g. 20/30) with a frame limiter (next-launch). |
| **Fast Bootup** | Dramatically faster boots via a chart-analysis cache. |
| **Custom Resolution** | Native 1080p/1440p/4K rendering and 4:3 SD-cabinet output (640×480). Off by default; applies at the next launch. |
| **Background Dancers** | Brings back the pre-World 3D background: a random DDR A3 stage with random A3 dancer(s) dancing behind the lane on every song, rendered by the game's own 3D engine from the files World still ships but never opens — with optional smooth or cel-shaded lighting and ink outlines over the whole scene, a BACKGROUND MOVIES choice for movie songs (off / thumbnail / on the stage's video screens — the default / DDR 5th Mix-style fullscreen movie behind the dancers / movie only, no 3D), a BIG HEAD toggle (every dancer's head at 3×), and BACKGROUND DANCER / BACKGROUND STAGE rows in the options menu with live 3D previews (plus DANCER SOURCE / STAGE SOURCE rows once custom models are grouped into source folders — see above). Off by default; see above. |
| **Gameplay Timing Fixes** | Deterministic, sound-card-locked music clock: no play-to-play onset jitter, no in-song drift, survives quick restarts and scrubs; assist tick re-laid to the sample its voice really started on. No score or judgement-window changes. On by default; applies at the next launch. |
| **Skip Intros** | Jump straight to the title screen at boot, skipping the various license splashes. |
| **Timer Freeze** | Freezes and hides all selection countdown timers. |
| **Anytime Speedmod Adjustment** | Change your speed mod at any point during a song, not just the first ~10 seconds. |
| **Announcer Mute** | Silences the announcer's combo callouts and cheers (per-player option). |
| **Hide Bottom Text** | Hides every bottom-of-screen status readout — ONLINE/CHECKING/MAINTENANCE, CREDIT/FREE PLAY/EVENT MODE, coin count, PASELI balances, and the attract-screen ID lines. Off by default (it removes operator-useful info). |
| **Real Speed Fix** | Real Speed scroll uses Core BPM instead of Max BPM — sane scroll on variable-BPM songs. |
| **Power User Statistics** | Live ms-error/EX/calorie stats or a streamlined judgement-count readout, as a side column or a bottom/top line; pacemaker→ms-error swap, CSV step export. |
| **Music Wheel Song Length** | Shows each song's real play length (M:SS) next to the BPM at song select. |
| **Movie Size Customization** | The web-portal VIDEO SIZE setting (fullscreen/on/off), in-game. |
| **WebUI Options** | Web-portal cosmetics in-game with live previews, plus weight/calorie profile settings. |
| **Split SSQ Auto-Discovery** | Finds split chart files (`<song>_N.ssq`) on disk instead of trusting the game's hardcoded per-version list — newer chart data loads correctly on older game builds. Game builds from 2026-10-27 on find those files themselves, so there the mod stands down and shows as off. |
| **Note Types Expansion** | New note types for custom charts — ITG-style **mines** are fully supported. |
| **StepMania Packs** | Plays StepMania packs from `stepmania/Songs/` as native songs once `ddr_world_hook_prep.exe` has indexed them: a STEPMANIA folder/series (the Filter menu and sort work inside the folder), mines and scroll gimmicks, auto-sync through the per-song judgement offset, score submission always suppressed, marathon-length charts (five-digit combo counter). See above. |
| **Series Expansion** | Custom VERSION filter categories for custom song packs (config-driven). Always on while StepMania Packs is enabled, whatever this mod's own toggle says. |
| **Improved Song Title Sorting** | The song-select FILTER menu's MUSIC TITLE list gets one entry per letter — A to Z five per row, then OTHER — instead of three-letter groups, ahead of the unchanged kana lines. Pick one letter to see only the songs that start with it. On by default. |
| **Folder Expansion** | Custom genre folders in the song wheel (config-driven). A folder can be marked `exclude_from_all_music` so its songs (e.g. long versions) stay out of ALL MUSIC and only appear in their own folder. A folder marked `filter_menu` gets the Filter menu and the sort button, as in ALL MUSIC. Always on while StepMania Packs is enabled (its STEPMANIA folder is built here), whatever this mod's own toggle says. |
| **Song Limit Expansion** | Lifts the game's fixed-size song limits for large custom libraries: the XML arena (1→64 MiB), the 65,535-node property cap, the chart-record pool (4,096→131,072), the arc loader's chunk (512 KiB→4 MiB) and the texture table (4,096→32,768). Required by StepMania Packs. |
| **Background Movie Sync** | Keeps music videos in sync across restarts, scrubs, and loops (always on; can only improve on stock). |
| **Non-Native OS Support** | Keeps the game stable under CrossOver/Wine (background-movie handling). |
| **SMX Hardware** | Native StepManiaX Dedicated Cabinet support: pads as input, DDR lights on the pads and cabinet. Turns on **Touch Controls** for the touchscreen. See below. |
| **Touch Controls** | Play the game's own screens with a touchscreen or mouse: tap to advance, language and mode select, tap / drag / flick the music wheel, difficulties and folders, the options menu, filter, sort and stage skip, dan break time, the payment window (tap an option, tap it again to buy), the results tabs, swipe and double-tap gestures and a training A / B pad during a song, the mod menu by touch (hold a top corner), an on-screen pinpad with INSERT CARD per player (hold a bottom corner), e-amusement entry (login cards, PIN, dancer name, region, agreement) and the operator (TEST) menu's arrows (both styled like the SMX touch overlay) and its rows. Cabinet buttons keep working. Off by default (always on with **SMX Hardware**); see [Touch Controls](#touch-controls). |

## Your Scores Are Safe

The modpack takes score integrity seriously. Anything that would make a score dishonest — Autoplay, Assist Tick, a quick-fail that skips the results screen, an altered Training Mode run, a non-100% song speed — marks that song, and marked scores are **never submitted to the server**. Your profile, settings, and cosmetics still save normally. Autoplay additionally renders a visible watermark so videos of autoplayed runs are identifiable. In a Versus Bot session the bot's side carries the same mark (it never reaches the server) while your own side is saved exactly as in any stock play. StepMania-pack songs are always marked: the server never learns they exist. If the safety machinery ever can't initialize, the modpack errs on the side of submitting nothing.

## The Game Identifies Itself as a Modded Build

With the modpack loaded, the game always reports the software revision letter **`M`** in its identity string — e.g. `MDX:J:F:M:2026082500` instead of the stock `MDX:J:F:A:…` — on the title screen, in the test menu, and in every request it sends to the server. This is unconditional (it does not depend on which mods are enabled) and requires no configuration; your `prop/ea3-ident.xml` is not modified on disk. It lets a server tell modpack cabinets apart from stock ones. (`M` was chosen over the community's `X` on purpose: bemaniutils-based servers treat a DDR rev of `X` as an "omnimix" install and file its scores under a separate version key; `M` has no special meaning to any known server and is handled like a stock revision.)

## Settings & Configuration

Almost everything is adjustable in-game (mod menu for cabinet-wide settings, the options-menu tab for per-player settings). Per-player settings follow your card — with a supporting server they roam with your profile; without one, they persist locally on the cabinet.

Everything else lives in the single `mod-config.json` in the game folder (included with the release; menu-driven settings are written back to it automatically). You only need to edit it by hand for operator-level knobs:

<details>
<summary>Operator config sections (click to expand)</summary>

| Section | What it controls |
|---------|------------------|
| `mods` | Master on/off per mod (also editable from the mod menu) |
| `layeredfs` | Mod-file folder location, allow/blocklists, verbose logging |
| `series_expansion` / `folder_expansion` | Custom series/folder definitions for custom song packs |
| `custom_options` | Option persistence gates, preview tuning, menu ordering/placement |
| `timing_offsets` | The four cabinet timing offsets (also editable in the mod menu) |
| `fps_unlock` | FPS preset list + selection (also editable in the mod menu). Values above 60 request that fullscreen refresh rate (the monitor must offer it; ignored in windowed mode); values below 60 (10–59, e.g. `20`, `30`) keep the stock 60 Hz and cap the frame rate instead |
| `gameplay_timing_fixes` | Gameplay Timing Fixes: `audio_clock.mode` (`fit` default — averages the coarse DirectSound cursor and lets it drive the in-song clock; `anchor` — reads the cursor once per song to fix the 0–10 ms startup error, then runs the song on the game's own clock (the conservative choice if you'd rather not have the sound card's reported position steer the clock mid-song); `raw` for platforms whose cursor is already smooth), `audio_clock.window_seconds` (2–60, default 10), `audio_clock.latency_bias_ms` (added to the mean-preserving latency constant; normally 0 — auto-calibration absorbs any residual), `assist_tick_alignment` (default `true`) — all boot-only (next launch) |
| `resolution` | Custom Resolution: `output` (`WxH`; 16:9 = native render at that size, 4:3 sizes = SD-cabinet mode at the stock 1280×720 render), `presets` (RESOLUTION row choices), `sd_present` (`crop` / `letterbox`, 4:3 only) — editable in the mod menu (RESOLUTION / SD PRESENT MODE); `test_menu_scale` (operator-only multiplier on TEST-menu text size); all apply at the next launch |
| `quick_restart` | Restart countdown (also editable in the mod menu) |
| `training_mode` | Scrub step sizes |
| `music_wheel_song_length` | Position/size of the length readout |
| `per_song_judgement_offsets` | `mirror_players` — sync both players' offsets (solo home setups) |
| `stepmania_packs` | StepMania Packs: `exclude_from_all_music` (default `true` — songs only in the STEPMANIA folder), `audio_cache_mb` (converted-bank cache budget, default 1024), `auto_sync` (default `true`), `gimmick_policy` (`hide_chart`), `scroll_gimmicks` (default `true`). The mod toggle applies at the next launch |
| `non_native_os_support` | Background-movie mode under Wine (`suppress` / `fallback`) |
| `background_dancers` | Background Dancers: `style` (`random` / `stock` / `lit` / `cel`, or a DDR Universe style: `contrast` / `highlight` / `shadow` / `negative` / `mono` / `sepia` / `outline` / `stencil` / `stencil_rainbow` / `thermo` / `mercury` / `candy` / `bubble` / `crystal` / `xray` — LIGHTING STYLE), `outlines` (SCENE OUTLINES), `bpm_sync` (default `true` — dancers, stage props and camera run at the song's tempo, half a second of choreography per beat, in phase with the chart's beats), `stop_slow` (default `true` — 1/12 speed through a chart STOP, as in DDR A3), `movie_mode` (`off` / `thumbnail` / `stage_screens` / `fullscreen` / `movie_only` — BACKGROUND MOVIES, default `stage_screens`, see above), `custom_content` (default `true` — also load the dancers/stages under `data_mods/custom_models/`, see above) and `big_head` (default `false` — BIG HEAD, every dancer's head at 3×). All seven are also rows under BACKGROUND DANCERS in the mod menu; `style` and `big_head` apply immediately, `outlines` shows or hides the outlines immediately where they were built (and builds them from the next song), `bpm_sync` / `stop_slow` / `movie_mode` apply from the next song, `custom_content` at the next launch. The former `outline_px` / `outline_px_stage` / `outline_style` / `outline_layer_colors` keys are ignored (the outline is Dancing Stage Unleashed's own) |
| `online_battle` | Online Battle: `transport` (`online` / `lan`, next launch), `room` (four digits, or empty for the public queue), `waiting_notices` — all also in the mod menu; `server_url` (operator-only: a battle server other than the e-amusement one) |
| `player_perspective` | HALLWAY/DISTANT geometry tuning |
| `s_marvelous` | S-Marvelous window in ms (`window_ms`, 1–16, default 12), judgement word art, and the S-Marvelous combo on DDR SELECTION skins with per-grade combo colours (`judgement_color`: `purple_shadow` / `all_purple`), receptor flash on an S-Marvelous hit (`receptor_flash`: `purple` = violet burst, default / `white` = identical to Marvelous) — all also editable in the mod menu. The stock Marvelous word's shimmer is always muted (the old `marvelous_shimmer` key is ignored) |
| `shader_fixes` | Arrow anti-aliasing toggle (`anti_aliasing`, also editable in the mod menu, next launch). The scene-shader variants Background Dancers uses are synthesized whenever both mods are on; the lighting knobs live under `background_dancers` |
| `overlay_menu` | Mod-menu theme/opacity (managed by the APPEARANCE tab) |
| `smx_hardware` | SMX cabinet support: card ids, light toggles, pad style (most also editable in the mod menu) |
| `touch_controls` | Touch Controls: the eight mod-menu settings plus operator-only gesture thresholds, touch-pad options (`p1card` / `p2card`, `pin_pad_shuffle`, `pad_arrows`), the coin / service / test-menu rows (`operator_actions`) and diagnostics (`log_input`, `debug_outlines`, `debug_tap_log`, `afp_inspector`) — see [Touch Controls](#touch-controls) |

All keys are optional; missing keys use sensible defaults.

</details>

## StepManiaX Cabinet and Touchscreen Support

If your DDR World rig is built on a **StepManiaX Dedicated Cabinet**, the
`smx-hardware` mod drives the whole cabinet natively over USB.

- **Pads as input** — stage panels play the game, with the same latency-first
  design as the SMX SDK (dedicated reader threads).
- **Lights** — DDR's per-arrow stage lighting, corner lamps, marquee, monitor
  strips, and spotlights all mirror onto the SMX hardware.
- **Touchscreen** — [Touch Controls](#touch-controls) is turned on
  automatically while `smx-hardware` is enabled (whatever its own toggle
  says), so the game's own screens, the mod menu (hold a top corner) and the
  operator menu work by touch. **Hold a bottom corner** for a second to show
  that player's touch pad: the cabinet-style pinpad with HIDE OVERLAY and
  Insert Card, in the look of the old SMX touch overlay. Pinpad gestures
  (0-0-0 mod menu, quick restart, etc.) work from it too.

Setup notes:

- The game must be running in Gold-Cab/BIO2 mode; the mod's default
  `force_gold_cabinet` handles the usual case automatically.
- **Card-in:** set `smx_hardware.p1card` / `p2card` in `mod-config.json` to
  your e-amusement card UID (the same 16-hex-digit value a spice2x card file
  uses). The touch pad's Insert Card button only appears when a card is
  configured (`touch_controls.p1card` / `p2card` take precedence when set).
- The light toggles and the pad style live in the mod menu's **SMX HARDWARE**
  section (GLOBAL SETTINGS tab); the touch pad's size, opacity and extra
  arrow buttons and the touch lift grace (the IR frame's flutter absorber) in
  **TOUCH CONTROLS** (Pad Scale, Pad Opacity, Pad Arrows, Lift Grace).
- **The SMX touch overlay is gone.** Its always-on buttons are replaced by the
  touch pad above (same art, keys and place) and by Touch Controls. Its old
  settings carry over once: `smx_hardware.overlay_scale` / `overlay_opacity`
  become Pad Scale / Pad Opacity and `touch_debounce_ms` becomes Lift Grace,
  unless the `touch_controls` section already has those values;
  `overlay_enabled` is ignored. For the cabinet's menu buttons on screen, turn
  on Pad Arrows. If you used `smx-hardware` only for the overlay on a
  touchscreen without SMX hardware, use Touch Controls instead.

## Touch Controls

The **Touch Controls** mod lets you play the game's own menus with a touchscreen or a
mouse: tap a song to select it, drag the music wheel with your finger, tap a difficulty,
swipe to restart a song. There is no extra on-screen layer (apart from a few buttons the
game has no touch equivalent for: the versus results' CONTINUE, the
per-player touch pad and the operator menu's arrows) — your touches drive the game's real UI, and the **cabinet buttons keep working exactly as before** on every
screen. It is **off by default**: turn on **Touch Controls** on the mod menu's **MODS**
tab (it starts working immediately). While **SMX Hardware** is enabled it is always on
at start-up, whatever its own toggle says (an SMX cabinet is operated by its touchscreen). Its settings appear under **TOUCH CONTROLS** on the
GLOBAL SETTINGS tab while it is on.

**Supported devices**

- **Touchscreens and pens on Windows 8 and later** (Windows' pointer input), and
  touchscreens on **Windows 7** (Windows touch messages). Windows' own touch visuals
  (press-and-hold circles, tap feedback) are turned off for the game window.
- **Touch frames that report as a mouse** — IR frames, the SMX cabinet's screen, and every
  touchscreen under CrossOver/Wine. Turn on **Mouse Is a Touchscreen** so the mouse gets
  the touch frame's tolerance for a jittery finger (it is on by default when the
  `smx-hardware` mod is enabled).
- **A plain mouse or trackpad**, also under CrossOver on macOS / Linux: click = tap, the
  scroll wheel and two-finger trackpad scrolling scroll lists, right click = back.
- Two-finger gestures need a touchscreen that reports more than one finger.

**What you can do**

| Screen | Touch / mouse |
|--------|---------------|
| Attract loop, title, how-to-play, final results, game over | Tap anywhere = START. |
| Language select | Tap a language to light it at once (with its voice); tap it again — or double tap — to choose it. |
| Mode select | Tap SOLO / DUO / … to focus it, tap it again (or double tap) to start. With one player entered, a tap on either half decides for that player; with nobody entered, the half you tap begins. When battle is available, tap the "change to battle" / "change to normal" hint to switch pages. |
| Payment (after the mode is decided) | Tap a play option to move your cursor to it at once (options you can't pay for stay skipped, as with the buttons); **tap it again to pay / start with it**. As a money safeguard a tap only buys once your cursor is already on that option (and has been for a moment), so a quick double tap on an option only selects it. "Return": tap it, tap it again to go back. On the PASELI receipt, tap your half to close it. Each player uses their own window. |
| e-amusement entry | Each player's window answers touches on its own half of the screen. Tap a login card (guest / 2D code / e-pass) to light it, tap it again (or double tap) to choose it; on older builds without the cards, tap your half = play as guest. While the game waits for your e-pass or a 2D-code scan, a **two-finger tap** or right click cancels. New pass: tap SIGN UP or TRANSFER to light it, tap it again to choose. Agreement: tap YES or NO to light it, tap the lit one to answer (a tap elsewhere never answers). Every other entry window (a side that has not entered, popups, saves, errors, guides) = tap your half for START — at most one START every half second, so taps do not pile up behind network waits. |
| Results detail | Tap anywhere = START (skips the count-up, the pop-up windows, and finally closes). On the tabs: tap a tab's title to jump to it, tap the arrows or swipe for the next / previous tab — the content follows your finger, so **swipe left = next tab**, swipe right = previous — swipe up / down to scroll it; tap the e-amusement "send" mark = pinpad 1, the graph = pinpad 5 (graph type). With two players each acts on their own half only, a tap on empty space in the tabs does nothing, and a **CONTINUE** button at the bottom centre closes both results. |
| Song select — music wheel | Tap a song, folder header, Filter / Sort, Menu, Random… to move the cursor to it; tap the selected one again to choose it (a double tap does both). Drag the wheel and it follows your finger pixel by pixel; flick it to coast and it settles on a song. Mouse wheel / trackpad scroll moves a row per notch. Press and hold a song = the options menu (like holding START). Tap the sort strip under the wheel = next sort (pinpad 3). Right click or a **two-finger tap** = back (pinpad 7). |
| Song select — difficulty window | Tap a player's difficulty to step to it; tap the current one to get ready. Drag, flick or scroll a player's list to step through it. Tap the "options" item below the list = the options menu (pinpad 9), "back" = back (pinpad 7). |
| Song select — folder window | Tap a folder to move to it, tap it again to open it; drag the carousel (it follows your finger), flick or scroll it (vertical or horizontal). On a folder's confirmation dialog: tap YES or NO to answer (or swipe left / right to choose, tap elsewhere to confirm). |
| Song select — the side panel | Tap a ten-key legend key = that pinpad key (filter, options, sort, …). Tap the panel's record block at the top (or the empty item) = pinpad 1, which switches the side item — the way to the legend; tap the rival item = pinpad 0 (next rival). |
| Song select — Galaxy Brave and dan folders | Galaxy Brave: tap a trial card to select it, tap it again to open the trial; tap a trial icon to move to it, tap the current icon (or the card) to choose. Dan: tap a course in the list to move to it, tap the current one to choose; on the dan entrance tap CHALLENGE, BACK or OPTION. These folders have no Back card, so a **BACK** button at the top of the wheel goes back (pinpad 7; it also closes an open trial). The dan folder needs a 20260721 or newer build. |
| Options menu (song select, dan break time) | Tap a row to select it; tap the right / left part of its value to step it up / down (a value tap on another row selects and steps); tap a tab's title to jump straight to it — the tab appears at once, without stepping through the tabs between (if the tab titles can't be read, a tap on the tab strip goes to the next tab); drag or scroll to move through rows (the MODS tab's list follows). Tap outside, right click or two-finger tap closes it. In versus each player uses their own form. |
| Filter | Tap a category to put the focus on its items, tap items to toggle them; tap another category to go back to the category list; "return", "deselect all" and the group reset work by tap. The cabinet buttons see exactly the same focus and cursor afterwards. |
| Stage skip ("Skip" card) | Tap the left / right half of the stepper, skip, or cancel; tap outside to close. |
| Dan break time | Tap = continue (START); press and hold = the options menu. With the options open, taps act on the rows and a tap outside closes the panel. |
| During a song | Swipe left = Quick Restart, swipe right = Quick Fail (with **Quick Restart / Fail** on). Double tap the right half = fast-forward, the left half = rewind (with **Training Mode** on). With **Training Mode** on, **hold a bottom corner for one second** = show / hide a small A / RESET / B pad beside it (pinpad 4 / 5 / 6: A / B set the loop's start / end, RESET clears them; needs LOOP SONG, as on the pinpad); it hides when the song ends. Moving the lane cover by finger is opt-in (Lane Cover Gestures, below). Nothing else reacts to touch during a song, so a stray palm cannot change the song. |
| Any screen | **Hold either top corner for one second** = open / close the mod menu (like 0-0-0). |
| Any screen but a song | **Hold the bottom-left (P1) or bottom-right (P2) corner for one second** = show / hide that player's **touch pad**: the buttons of the retired SMX touch overlay — the same keys, art and place in that player's top corner, at **Pad Scale** / **Pad Opacity** (below; the art comes from `data_mods/touch_controls/`, without it plain keys are drawn) — HIDE OVERLAY (hides the pad again, like the corner hold), INSERT CARD (when a card id is set, below; without one the keys move up into its place), 0–9, 00 and the blank key (the pinpad, so pinpad shortcuts work everywhere). On the PIN screen the pad appears by itself for the player entering a PIN, with CLEAR and CANCEL in the same style below the keys (nothing else moves); HIDE OVERLAY or the corner hold hides it for that PIN entry. Tap your card number on the PIN screen to show the whole number (START). The corner hold itself never counts as a tap. |
| New e-amusement profile | Dancer name: tap a key to type it (BACK erases, the decide key finishes); on the notice before the keyboard, tap your half to continue. Region: tap a region to select it, tap it again to confirm; swipe left / right (or tap the page arrows) for the next / previous page. |
| Operator (TEST) menu | SMX-style menu buttons (both bottom corners, the touch pad's art at Pad Scale / Pad Opacity) press the buttons the menu reads, from either corner: UP / DOWN / START = player 1's (move the cursor, execute), LEFT / RIGHT = player 2's (the menu changes values only with player 2's LEFT / RIGHT) — so the menu moves and changes exactly as with the cabinet buttons. The menu's own rows are tappable too: tap a row to move the cursor there — at once, on the main menu and I/O CHECK too (GAME MODE / EVENT MODE, whose availability changes while the menu works, are reached by stepping) — tap the highlighted row again to execute it (an option's value still changes with the LEFT / RIGHT buttons); greyed-out rows and YES / NO prompts behave like the buttons would (tap NO / YES to choose, tap the chosen one to confirm). The button hints at the bottom of the screen are tappable as well: a hint naming buttons presses exactly those, together — "TEST + SERVICE BUTTON = EXIT" leaves the input and panel checks, "PLAYER1 START BUTTON + PLAYER2 START BUTTON = CLEAR" clears the panel check, "SERVICE BUTTON = EXIT", "START BUTTON = EXECUTE" and the like do what they say (hints offering a choice, like LEFT/RIGHT, do nothing). Screens without a plain list (virtual coin, shop name, the hardware checks) keep the buttons and hints only. Nothing else on the screen reacts to touch there, and the corner holds and touch pads are off; ENTER takes one press every half second. Works on any screen the menu opens from (TEST is the cabinet's own button, or the mod menu's **Open Test Menu** row with `operator_actions` on), also on a 4:3 screen where the menu is letterboxed. |
| Mod menu (while open) | Tap a tab, a row, or the player selector; tap anywhere on an ON/OFF row to toggle it; the selected number / choice row shows `<` and `>` around its value — tap them to step it down / up (choices wrap round, numbers stop at their ends), tap a choice's value to go to the next one; drag, scroll, or use the scrollbar to scroll. Tap outside the menu, right click, two-finger tap or the corner hold closes it. While the menu is open, touch goes only to the menu. |

**Touch pad privacy.** While a touch pad is shown (and for a second after) nothing is
logged with a position or a key, there are no ripples or highlights, and a key press
flashes the whole pad rather than the key. The pad sits beside its corner, inside the part
of the screen a 4:3 monitor shows, and moves up if it would cover the PIN boxes.

A ripple marks every tap and the item under your finger is highlighted while you press;
a small cursor shows where a mouse is pointing (it hides after a few seconds idle, and
never shows while **Mouse Is a Touchscreen** is on). Neither appears during a song or
on the PIN entry screen.

**Settings** (mod menu, GLOBAL SETTINGS → TOUCH CONTROLS; saved in the `touch_controls`
section of `mod-config.json`):

| Row | Key | Default | What it does |
|-----|-----|---------|--------------|
| Touch Feedback | `feedback` | ON | Ripples and press highlights. |
| Mouse Cursor | `cursor` | ON | The software cursor while a mouse is used. |
| Right-click = Back | `right_click_back` | ON | Right click = back at song select (the two-finger tap always goes back). |
| Mouse Is a Touchscreen | `mouse_is_touchscreen` | ON with `smx-hardware`, else OFF | Give the mouse the touch slop and lift grace (for touch frames that report as a mouse). |
| Lift Grace | `lift_grace_ms` | 150 (or the old `smx_hardware.touch_debounce_ms`) | Milliseconds a lifted finger may come back and still count as the same touch (IR frame flutter). Replaces the SMX overlay's Touch Debounce row. |
| Mouse Lift Grace | `mouse_lift_grace_ms` | 0 | The same for a mouse that is not treated as a touchscreen. |
| Gameplay Gestures | `gameplay_gestures` | ON | The swipes and double taps during a song. |
| Pad Scale | `pad_scale` | 100 (or the old `smx_hardware.overlay_scale`) | Size of the touch pad and the operator menu's buttons, in percent (50–150); they grow from their screen corners toward the centre. |
| Pad Opacity | `pad_opacity` | 60 (or the old `smx_hardware.overlay_opacity` × 100) | How opaque the touch pad and the operator menu's buttons draw, in percent (10–100). |
| Pad Arrows | `pad_arrows` | OFF | Add UP / DOWN / LEFT / RIGHT / START buttons to each touch pad (in that player's bottom corner) — the cabinet's menu buttons on screen, for anything touch does not cover. |
| Lane Cover Gestures | `gameplay_lane_gestures` | OFF | During a song with a lane cover set (HIDDEN+ / SUDDEN+ / HIDDEN+SUDDEN+): drag up / down on your half of the screen (anywhere when you play alone) and the cover's edge follows your finger — with HIDDEN+SUDDEN+ the nearer edge, both covers moving together; the position is kept like a cabinet-button move. A two-finger tap (or right click) shows / hides the cover (START); a hidden cover does not move. A drag that starts sideways is still a Quick Restart / Fail swipe. |
| End Session | — | (song select) | Shown at song select while a session is active and **Quick Logout** is on: tap END (or press RIGHT) to end the session right away (total results, save, logout — the same as triple-9). Closes the mod menu. |
| Insert Coin / Service Credit / Open Test Menu | `operator_actions` (operator key) | hidden | For a cabinet without buttons: tap INSERT = one coin, ADD = one service credit, OPEN = closes the mod menu and opens the test menu (the TEST button). Shown only when the operator sets `"operator_actions": true`, never inside the test menu, and not on the 20250805 ark (no seam; one line in `log.txt`). |

The mod rewrites the eleven keys above whenever a row changes (the action rows hold no
value), and once at start when it took a value over from the old SMX overlay settings.
Operator-only keys are read but
never written (add them by hand): `tap_slop_px` (20 — how far a finger may move and still
tap), `mouse_slop_px` (8), `long_press_ms` (500), `fling_min_px_s` (800 — the slowest
release that still coasts), `wheel_rows_per_notch` (1), `log_input` (false), the touch
pad's `p1card` / `p2card` (the card ids INSERT CARD uses, 16 hex digits like
`smx_hardware.p1card`, which is used when these are missing; no id = no INSERT CARD),
`pin_pad_shuffle` (false — shuffle the digits for every PIN entry), `operator_actions` (false — the coin / service / test-menu rows above), and the
diagnostics `debug_outlines`, `debug_tap_log` and `afp_inspector` (all false,
below). The
graces and slops are tuned for the SMX frame provisionally and may change once more
cabinets have been measured.

**Diagnostics for modders** (operator keys, `log.txt`): `debug_outlines` outlines every
tappable rectangle the game reports; `debug_tap_log` logs what each tap hit; and
`afp_inspector` logs, for every tap, the Flash clip path under it (for example
`/_level0/choice_usr/item_03_usr`) with the layer it belongs to — the tool for finding
clip names. The inspector only works with the game's original `libafp-win64.dll`; with any
other AFP runtime it logs one line at start and does nothing. On the PIN entry screen and
while a touch pad is shown nothing is outlined and the logs read `redacted` instead of
positions or names.

**Diagnosing a touchscreen:** set `"log_input": true` (or start the game with the
environment variable `DDR_TOUCH_PROBE=1`, which also works with Touch Controls off). `log.txt` then lists the screen's device class and maximum
contacts, the DPI, every touch/pen/mouse message the game window receives and how the
modpack recognised it (positions are hidden on the PIN entry screen). Attach that log when
reporting a touchscreen that misbehaves; turn it off afterwards.

**Windows edge swipes:** a swipe in from the screen's edge opens Windows' own panels
(Action Center, task view), and no application can turn that off for its window. On a
touch cabinet disable it machine-wide with the **Allow edge swipe** policy (Group Policy:
Computer Configuration → Administrative Templates → Windows Components → Edge UI → Allow
edge swipe = Disabled; or the registry value
`HKLM\SOFTWARE\Policies\Microsoft\Windows\EdgeUI` `AllowEdgeSwipe` = DWORD `0`), or run
the cabinet in kiosk / assigned-access mode.

## Playing on macOS / Linux (CrossOver/Wine)

The modpack is developed and tested under CrossOver, and includes dedicated support:

- Run spice2x with **`-icmphook`** so the game boots fully online (PASELI included).
- Background movies: the default mode safely disables them (Wine's video stack crashes on them otherwise). If you want videos, set `non_native_os_support.movie_mode` to `"fallback"`, launch with **`-audiohookdisable`**, and either convert your movies with `scripts/convert_movies.sh` or set up the native Windows Media runtime in your bottle ([full recipe](docs/native_wm_runtime_bottle_setup.md)).

## Troubleshooting & Bug Reports

- **Something's broken?** Open an issue and **attach `log.txt`** (spice2x's log from the game folder). If the game crashed hard, also attach `ddr_hook_crash.log` if present, and the mini-dump file if that's also present.
- **Menu labels missing / blank textures?** Reboot the game once — first-boot texture generation requires it.
- **Weird boot behavior after a game update?** Delete `data_mods/_cache/` — all caches rebuild automatically.
- **Updater trouble?** Attach `ddr_world_hook_updater.log` (game folder). A failed update rolls itself back; the files it replaced last time are in `.ddr_world_hook_updater/backup/`. `ddr_world_hook_updater.exe --check` tells you what it would do.
- **Investigating timing swings?** With Gameplay Timing Fixes on, `log.txt` alone already tells the story: each song's `audio_clock: armed … delta_vs_stock=±N ms` line is that play's stock startup error, and its `disarmed … in-song drift … = ±Z ppm` line is how far the game's tick and the sound card drifted apart during the song (in `fit` mode that drift was corrected; in `anchor` mode it was left in place — a large value there is the signal to prefer `fit`). For deeper digging, the optional `diagnostics.audio_sync` recorder captures per-hit errors, frame/judge work durations, gameplay clocks and verified internal audio-start/output-cursor observations without changing timing — and one `onset` row per song. See [capture instructions and limitations](docs/audio_sync_diagnostics_v2.md); `python3 scripts/analyze_audio_sync.py <csv>` summarises a capture. Leave it off outside diagnostic runs. When reporting a timing issue, attach both `log.txt` and `audio-sync-diagnostics-v2.csv` (the CSV is replaced on every launch, so copy it before relaunching).
- A mod that can't find what it needs in your game build disables just itself and logs a warning; the rest keeps working.

## For Developers

The modpack is a Rust hook DLL (`cdylib`) injected into the live game process. There are no game-file modifications and no static patches — everything happens in memory at runtime.

**Architecture philosophy — binary neutrality.** No hardcoded addresses, ever. Every game function and data structure is located at runtime via wildcard AOB signature scanning, RTTI/vtable walks, and RIP-relative derivation from scanned landmarks — so the DLL survives game data updates without a rebuild. Resolution failures degrade gracefully: a signature that doesn't match disables only the mods that need it. UI is rendered through the game's own widget, sprite, and animation systems rather than an external overlay, and hooks follow strict in-process discipline (one detour per target function with shared dispatchers, transactional byte patches with rollback, no panics across FFI boundaries).

**Tech stack:** Rust (nightly, pinned), [`retour`](https://crates.io/crates/retour) for detours, `windows` crate for Win32, `serde` for config, `image`/`texpresso` for the texture pipeline. Pure layers (audio DSP, file formats, decision logic) are dependency-free and host-tested; engine-facing code is validated on a live cabinet.

**Building:**

```bash
cargo xwin check --target x86_64-pc-windows-msvc   # fast type check
cargo test                                     # host tests (pure layers)
./build.sh                                     # release builds via cargo-xwin: DLL, updater and prep tool (ONLY=dll|updater|prep for one)
./build_win7.sh                                # Windows 7-compatible builds: DLL, updater and prep tool (ONLY=dll|updater|prep for one)
cargo test --manifest-path updater/Cargo.toml  # the auto-updater's host tests
./scripts/validate_prep.sh                     # the StepMania prep tool's tests (incl. the DLL's mounted suites) + a smoke dry-run
./scripts/publish_packs.sh                     # build the optional dancer/stage packs from the assets checkout, upload the changed ones
./scripts/build_release_archive.sh             # release/: base zip (Win7 DLL + updater + prep tool + data + pack catalog), bare exes, tester install .bat
scripts\build_release_distribution.bat         # Windows: release\ = unzipped game-folder image (base + every pack when the assets checkout is present)
```

Output: `target/x86_64-pc-windows-msvc/release/ddr_world_hook.dll`. On Windows, a plain `cargo build --release --target x86_64-pc-windows-msvc` works too. The auto-updater (`updater/`) and the StepMania prep tool (`prep/`, which mounts the DLL's own conversion code by `#[path]` so the cache it writes is exactly what the game validates) are separate crates; the release scripts build both with the same Windows 7 recipe and refuse to package any binary that would not load on Windows 7. Both release scripts ship the Background Dancers custom models pre-packed as `.arc` files (`scripts/pack_custom_models.py`); the checkout keeps them as loose folders.

**Where to start reading:**

- [`AGENTS.md`](AGENTS.md) — codebase map, per-feature entry points, and engineering rules
- [`.agents/summary/index.md`](.agents/summary/index.md) — generated architecture documentation
- [`docs/`](docs/) — the reverse-engineering research notes behind each feature
