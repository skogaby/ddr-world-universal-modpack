# Progress: song-select-controller

- [x] Pure `controllers/song_select_logic.rs`: `active_window` (overlay wins; exactly one of
      music / folder / difficulty, else `None`), `WheelTaps::plan` over `focus.rs` (select /
      commit / commit behind a queued selection / dropped selection refocuses / per-side
      1 s commit lockout / current item re-selected while another selection is queued / the
      spot rule). 16 tests; harness 140/140 (nested `touch_controls::controllers` mount).
- [x] `controllers/song_select.rs`: accepts while `song_select_view()` resolves; window from
      the View's panels; hit from the MusicPanel with `is_wheel_item`; Down times per
      contact; GridSelect + After(Changed, MoveSound); START (After(Succeeded) when behind).
      Registered after `advance`.
- [x] Found live → **spot rule**: selecting a card in another row scrolls the wheel at once,
      so the second click of a double-click landed on a different card (two selections, no
      commit). A tap inside the pending item's tap-time rect within the 400 ms pending window
      now counts as a tap on that item.

Status: Complete (uncommitted — maintainer commits manually)
