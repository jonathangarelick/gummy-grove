# Gummy Grove

**They have guns. You have jellybeans.**

![A gummy bear in sunglasses steps out under the umbrellas of a narrow alley and shouts "CONTACT!"](docs/contact.jpg)

Gummy Grove is a first-person shooter set in a gummy-bear favela. The Gummy Armed Forces have seized the Grove and they are carrying real firearms. You get a proper carbine, but the only ammunition left in town is candy.

It is a native macOS game written in Rust on a custom Metal renderer, with ray-traced shadows from Metal Performance Shaders. There are no asset files: every mesh, texture, sound and note of music is generated in code when the game starts.

The setting is a homage to the Favela map from Call of Duty: Modern Warfare 2, rebuilt with candy in place of everything else. It is meant as affectionate parody and is not intended to offend anyone.

## Play

You need a Mac with Apple silicon and a [Rust toolchain](https://rustup.rs).

```bash
git clone https://github.com/jonathangarelick/gummy-grove
```

```bash
cd gummy-grove
```

```bash
cargo run --release --locked
```

| Key | Action |
| --- | --- |
| WASD | move |
| Shift | sprint |
| C | crouch, or slide while moving (in Roll Call only out of a sprint, until somebody notices you) |
| Space | jump, climb ledges |
| Click / right click | fire / aim down sights |
| V | melee |
| E | pick up dropped weapons, armor and other people's paperwork |
| 1 2 3 4, Q, wheel | weapons |
| R | reload |
| F | Sugar Rush when the meter is full |
| M | mute |
| Esc | pause |
| F11 / F3 | fullscreen / frame rate in the title bar |

Progress saves to `~/Library/Application Support/GummyGrove/save.json`.

## What is in it

| | |
| --- | --- |
| ![Eight gummy bears lined up on a football pitch, seen over the sights from a rooftop, while their sergeant reads out "LITTLE KEVIN?"](docs/rollcall.jpg) | ![Painted stairs climbing between brick houses, past a fruit stand under a striped awning](docs/alley.jpg) |
| ![A rocket comes at you across the square at night, under strings of bunting and a giant golden bear](docs/night.jpg) | ![Arriving under water behind a diver scooter, on the way up the boat ramp](docs/dive.jpg) |

- **A town to get lost in.** Some 950 houses stacked up a hillside above the bay, with alleys, stairs, passages under houses, a market, a football pitch and a dozen rooms you can walk through. Almost every roof can be climbed. In Roll Call a marker shows you the next corner; after that you are on your own.
- **A campaign of nine missions** across morning, sunset, overcast and night, plus an endless arcade mode. It opens with **Roll Call**: nobody knows you are there yet, and a sergeant is reading out names. Bears who have answered will not be missed. After that the objectives are to clear waves, survive the clock, hunt marked targets and bring down King Gummy.
- **Bears with something to do.** In Roll Call nobody expects you: they stand guard, walk their rounds, gossip and answer to their names. When one does notice you, he has to finish his sentence before anybody else knows.
- **Eight kinds of bear**: pistols, knives, rifles, riot shields, rockets, snipers, a sergeant with a clipboard and the King with his minigun. They take turns attacking, strafe, come up onto the roofs after you, and complain loudly.
- **Take their weapons.** Shoot a gun arm off, or just finish the bear, and it drops what it was holding. Pick it up and you have one magazine of the real thing: pistol, AK, sniper rifle, RPG or the King's minigun.
- **Three guns of your own** that fire candy: a jellybean carbine, then a gumball shotgun and a jawbreaker launcher unlocked through the campaign.
- **Movement with weight**: sprint, slide, mantle onto rooftops, lean into turns, and a weapon that trails behind your aim.
- **Sugar Rush**: fill the meter and everything slows down except you.
- **Two ways in**: by parachute over the bay, or under the water behind a diver scooter and up the boat ramp.
- **Progression**: ranks, candy to spend on upgrades, and perks such as a third slide charge or kills that explode during Sugar Rush.

![The full cast of bears lined up on the quay at sunset](docs/cast.jpg)

## How it is drawn

The renderer is about 1,700 lines of Rust and Metal Shading Language, and the whole game about 13,500. The shaders are compiled when the game starts.

- **Ray-traced shadows and ambient occlusion.** The level goes into an `MPSTriangleAccelerationStructure`. Each frame a compute kernel generates shadow and occlusion rays at half resolution, `MPSRayIntersector` traces them, and the result is accumulated over time and cleaned up with an edge-aware blur.
- **Bounced light.** Probes two metres apart look around the town with a few dozen rays each, on the CPU and in the background, and note how much light reaches them from every side: sky, sunlight thrown back by the walls in their own colours, lit windows and lamps. The shaders read the result as one 3D texture. Every street lamp also gets a small map of what it can see, so its light stays in its own alley.
- **Jelly, not plastic.** The bears are not meshes. Each one is a signed-distance shape ray-marched in the fragment shader and shaded as a clear, faintly cloudy medium: colour comes from how much jelly a ray crosses, the scene behind is refracted and blurred through the body, sunlight glows through thin parts, and the shadows they cast are tinted with a bright centre.
- **Procedural materials.** Hollow brick, flaking plaster, poured concrete, worn asphalt, corrugated iron and glazed tiles are generated on the CPU as albedo, normal and roughness layers. The shader ages them where they are: every brick has its own tone, paint comes off down to the brick, rain streaks run from the roofs and damp climbs from the ground. Graffiti, shop signs, posters and murals are drawn into a decal atlas.
- **A generated town.** The street plan is a small map of characters. Houses, roofs, wires, washing lines, shops, stairs, the hills behind and the bay in front grow from it, the same way every time.
- **The rest of the frame**: deferred shading, a sky with heaped clouds, stars and a moon, haze, reflective puddles and water, temporal anti-aliasing, bloom with `MPSImageGaussianBlur`, filmic tone mapping, and `MPSImageLanczosScale` to bring the internal image up to the window.
- **Sound** is a small software synthesiser: every gunshot, bear voice and the adaptive music are generated on the audio thread.

Before the town was rebuilt, a frame took about 9 ms of GPU time on an M1 Pro in a 2880×1800 window (rendered at 1832×1144 and upscaled). The new town has about four times the triangles and many more lamps, and has not been timed on a Mac yet.

![Firing a captured AK in the market at sunset, the popped head of a bear with a red headband in the air](docs/ak.jpg)

## Tests

The game tests itself without a person at the keyboard. All of these use a throwaway save file.

```bash
cargo run --release --locked -- --bot
```

An aim-bot plays all nine missions and the first eight arcade waves with no window and reports each outcome. In Roll Call it finds its own way up the hill, waits for each bear to answer, and gets out again.

```bash
cargo run --release --locked -- --uitest --rich
```

Clicks through the menus: briefing, deploy, pause, settings, an armory purchase, arcade.

```bash
cargo run --release --locked -- --smoke 300
```

Opens the real window, plays 300 frames and prints frame timings.

```bash
cargo run --release --locked -- --shot out.png --mission 1 --t 30 --play
```

Renders one frame to a PNG. Useful flags:

| Flag | Effect |
| --- | --- |
| `--mission N`, `--t SECONDS`, `--play` | start mission N of the campaign (0 is arcade), run it for a while, let the bot play |
| `--log`, `--limit SECONDS`, `--mortal` | with `--bot`: print what is said and done, give up earlier, let the bot die |
| `--freeze-when N` | stop time once N bears are in clear view, then take the picture |
| `--intro` | keep the insertion sequence instead of skipping it |
| `--screen map\|brief\|armory\|settings\|pause\|results` | show a menu screen |
| `--gun N`, `--give ak\|pistol\|sniper\|rpg\|minigun`, `--ads` | choose what is in your hands |
| `--lineup`, `--pal morning\|sunset\|overcast\|night`, `--noui` | all eight kinds of bear on the quay (with `--cam --z 79 --noui`), the lighting, no menu |
| `--cam --x --y --z --yaw --pitch --fov` | place the camera by hand; `--cell I,J` stands it on that square of the town plan |
| `--w`, `--h`, `--scale` | output size and internal render scale |

## Layout

| Path | What |
| --- | --- |
| `src/main.rs`, `src/ui.rs` | the window, the flags above and the test player; boxes, text and buttons |
| `src/town.rs`, `src/house.rs` | the street plan and the houses that grow from it |
| `src/yards.rs`, `src/dress.rs` | roofs and rooms; alleys, stairs, shops and cables |
| `src/arena.rs`, `src/backdrop.rs` | cover, which differs from mission to mission; the hills, the bay and the city across it |
| `src/world.rs`, `src/nav.rs` | the finished town, what is solid in it, and how bears find their way |
| `src/gfx.rs`, `src/shaders.metal`, `src/probe.rs` | the renderer and the bounced light |
| `src/tex.rs`, `src/mesh.rs` | procedural materials and decals, the mesh kit |
| `src/guns.rs`, `src/bear.rs` | weapon and gear models, bear poses |
| `src/game.rs`, `src/game/steps.rs`, `src/game/hud.rs` | movement, combat and bear AI; missions played place by place; HUD and menus |
| `src/meta.rs` | campaign, upgrades, perks, the save file |
| `src/audio.rs` | the synthesiser |
| `web/` | the original three.js prototype, kept for reference |

## Notes

- Apple silicon Macs only. It has been run on one machine, an M1 Pro on macOS 27.
- This is a fan project. It is not affiliated with or endorsed by Activision or the Call of Duty series, and uses none of their assets.
- Interface, shop signs and graffiti use fonts that ship with macOS (Arial Rounded, Impact, Marker Felt).
- The pictures on this page come from the game's own shaders, run on a software stand-in for Metal, so the lettering differs a little from what you see on a Mac.
- Dependencies are locked to versions at least seven days old at the time of locking; build with `--locked`.

## License

[MIT](LICENSE).
