# KH3 Party

> **Terms.** Code mods for Kingdom Hearts II Re:Written are open source and free:
> this mod's source is published under Apache-2.0, it is never sold or put behind a
> paywall, and it holds no game files. Full terms: `docs/modding/MOD-TERMS.md` in the
> rewrite.

A code mod for Kingdom Hearts II Re:Written. Every member of a world's party fights at
once, as in Kingdom Hearts III: the world's guest joins **beside** Donald and Goofy
instead of taking one of their places. In the Land of Dragons, Mulan fights with Sora,
Donald and Goofy; in Beast's Castle, Beast does; and so on.

## What it does in the game

- On entering a world with a guest, the guest loads for a moment and then appears
  near Sora as a third member, with its own AI, attacks, specials and battle voices.
- The third member has its own HP gauge, above Goofy's. Everyone heals everyone:
  the guest's Cure or items reach itself, Sora, Donald and Goofy, and theirs reach it.
- On going to a world whose party does not hold the guest, the guest leaves the field.
  The next world's guest takes the departed guest's place, and Donald or Goofy coming
  back stands near Sora.
- **Party** (the second command deck) benches instead of swapping: pick a member to
  send them out of the field, pick the benched one to call them back, or pick someone
  else while one is benched to trade the two. Auto Change brings the benched member
  in when a member with the ability falls.
- Turn the mod off and the party is the game's two again right away.

## How it works

All of the mod's rules are in `src/lib.rs`. The game adds nothing for this mod: it
offers general party calls to every code mod (host API 1.4, permission `party`), and
the mod uses them:

- `party::manage(true)`: the mod decides who stands in the field, and the game's
  Party list and Auto Change send it events instead of swapping.
- Each tick the mod reads the world's party row (`party::row`) and the place's members
  (`party::place`), and with `party::out`, `party::remove` and `party::join` brings
  the field to what the row holds, one change at a time.
- The bench and the trades are the mod's own state, driven by the `PartyCommand` and
  `PartyAutoChange` events (`party::call` for Sora's call).

## If it does not work

The mod writes every decision to `kh3-party-log.jsonl` in its cache folder:
`mod-cache\kh3-party\` in the game's data folder (`.local\test-room` in a
development checkout, else `%LOCALAPPDATA%\KH2FinalRewrite`). If a guest does not
join, send that file. No file at all means the mod never started: check the Mods
screen.

## Needs

Host API **1.4** (the `party` and `cache` permissions). That is in the rewrite's
working copy beside this folder; a game build without it refuses the mod on the Mods
screen.

## Build

The rewrite's checkout must sit beside this folder (`..\KH2FinalRewrite`), since the
mod builds against its SDK. From this folder:

```powershell
.\pack.ps1
.\pack.ps1 -Install <the game's mods folder>
```

The `.kh2mod` is written to `out\kh3-party.kh2mod`. By hand: `cargo build --release --target
wasm32-unknown-unknown` (the toolchain file installs that target).

## License

Apache-2.0 (see `LICENSE`).
