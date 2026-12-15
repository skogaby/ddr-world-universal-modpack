# Plan: two-finger-tap-recognition

Status: Approved 2026-12-14 (design Amendment 2 / R11a, maintainer-directed; standing breakdown approval)

## Test scenarios (gesture.rs, shapes = TWO = two_finger_tap only unless noted; grace 150)
1. Pair: down(1,500,300,0), down(2,700,300,30), up(1,80), up(2,100) → finals = Cancel 1, Cancel 2;
   no Tap; last event Secondary{at (600,300), TwoFingerTap}.
2. Window: second down at 151 ms → no Secondary; contact 1 Taps (ordinary).
3. Distance: second 401 px away → no Secondary; contact 1 Taps.
4. Movement: contact 2 moves 30 px (slop 20) → no Secondary, no Tap, no Drag (even with DRAG shapes
   also requested), one Cancel each.
5. Late lift: up(2) at 520 → no Secondary, Cancel ×2.
6. Third contact: down(3) during the pair → no Secondary, contacts 1 and 2 Cancel; 3 ordinary.
7. Long hold: both held 600 ms with LONG requested → no LongPress, no Secondary.
8. Grace 0 hold: grace_touch 0, single tap down 0 up 40 → no Tap at tick 100; Tap at tick 150.
   Without the shape → Tap at once. Grace 0 pair where the first lifted before the second
   (down1 0, up1 40, down2 60, up2 120) → Secondary, no Tap.
9. Double-tap guard: down1 0, up1 40, down2 120 (gap 80 > 50) at 100 px → no Secondary, two Taps.
10. Unrequested: TAP_ONLY → no Secondary.
11. Mouse + touch never pair.
12. Every paired contact closes exactly once; a right click is `SecondaryBy::RightClick`.

## Implementation
- Recognizer state: `cand: Option<Candidate>` (first Touch/Pen contact while alone), `pair:
  Option<Pair>` (two contacts, mid, deadline, dead, open count), `held: Option<HeldTap>`.
- Down: flush/expire held tap; pair active → dead (third); cand matching → pair; else drop cand;
  new lone Touch/Pen contact + shape → new cand.
- moved(): paired → leave slop = dead, no events. cand leaving Pressed → drop cand.
- check_long_press: skip paired tracks.
- Lift: paired → after deadline = dead.
- ended(): paired → Cancel + close pair (Secondary when last and alive). Cand Pressed tap whose end
  precedes the hold deadline → hold.
- Cancel: paired → dead + close.
- tick: flush held when due. cancel_all: held → Cancel; clear cand/pair.
- Song select: SHAPES/FRAME_SHAPES two_finger_tap true; on_secondary(by): RightClick gated by
  right_click_back; TwoFingerTap not.
