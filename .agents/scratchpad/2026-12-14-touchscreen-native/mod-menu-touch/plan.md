# Plan: mod-menu-touch

1. Pure layout + hit map + navigator scroll (tests first) → mount in `validate_mod_menu.sh`.
2. Pure corner detector (tests first) → mount in `validate_touch_controls.sh`.
3. Glue `mod_menu/touch.rs`; router: corner observation, menu routing + shapes, toggle orphaning.
4. Gate; live Mac run (title, attract, song select, gameplay, e-amusement entry).
