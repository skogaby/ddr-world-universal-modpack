# Progress: sort-and-stage-skip

- [x] RE: SortCard (402×0) builds its "music_card_bottom" bar layer at (card x, 650) in
      `setActive`; its `text_usr` is a hidden TextWidget placeholder. StageSkipPanel::OnStart
      0x194a20: grid [VirtualSelectBox, cancel VB (event 8), skip VB (enabled while a later
      stage exists)].
- [x] `derive_sort_card` (`sort_card_layer_offset` 0xC0 ×7); `bm2d_api::pool_entry_layer_id`
      (pointer must be exactly a pool slot); `ui_tree::{sort_bar_layer, clip_box}`; song select
      Sort-bar tap → pinpad 3 (600 ms per side), highlight.
- [x] `controllers/stage_skip.rs` (`Kind::StageSkip` clips, GridSelect + `After{Landed}`
      LEFT/RIGHT/START, back = pinpad 7).
- [x] Sweep ALL GREEN ×7 (gaps identical to the pre-step sweep), shape_diff identical for
      `send_key_event{,_body}`.

Status: Complete (uncommitted — maintainer commits manually)
