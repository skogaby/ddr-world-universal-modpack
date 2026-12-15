# Progress: horizontal-wheel

- [x] `WM_MOUSEHWHEEL` (0x020E) in capture; `RawKind::Wheel{delta, horizontal}`,
      `ContactEvent::Wheel{…, horizontal}`, separate accumulator, `TouchEvent::HWheel{at, cols}`
      (+ = right, × wheel_rows_per_notch); probe trace; debug `hwheel X Y N [D]`;
      `scroll.sh --horizontal`; README row.
- [x] Tests: `horizontal_wheel_accumulates_apart` (gesture), hwheel parse / steps
      (debug_script); existing literals updated. Live: `hwheel 640 300 2` → 2 columns,
      two 60-deltas → 1.

Status: Complete (uncommitted — maintainer commits manually)
