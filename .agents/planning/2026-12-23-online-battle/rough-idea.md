# Rough idea — Online battle ("in-shop battle" over the internet)

Date: 2026-12-23

Maintainer's request:

> Spec out with /pdd changes in both the modpack and bemanibuddy to enable "in-shop battles"
> over the internet, with bemani-buddy acting as a score relay to get around the need for port
> forwarding, and also have it act as a matchmaking broker of sorts.

Added during orientation:

> Can we also scope out enabling matchmaking for all cabinet types, without relying on forcing
> gold cabinet mode?

> It'd also be good to patch out the check against loopback peers, so I can test matchmaking with
> 2 instances running on my laptop.

## Sources

- `docs/in_shop_battle_system.md` (commit `c5e73fa`): the battle system end to end, plus a first
  design for internet play (its section 9).
- `docs/in_shop_battle_local_versus_research.md`: the battle HUD actor.
- The `dance-dance-decompiled-world` repository (build 20261124): source of truth for the game.
- The `bemani-buddy` repository: the server half of this feature.
