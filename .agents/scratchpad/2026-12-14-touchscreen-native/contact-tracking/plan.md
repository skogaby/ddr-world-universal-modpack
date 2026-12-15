# Plan: contact-tracking

Status: Approved 2026-12-14 (covered by the approved design + plan; auto mode)

Test scenarios (contacts.rs `#[cfg(test)]`): flutter re-attach (60 ms / 10 px) with End only
after the last lift's grace; far (60 px) and late (151 ms) Downs are new contacts; grace per
source incl. `mouse_is_touchscreen`; activation click ignored whole; letterbox bar rejects a
new contact and clamps a drag; triple delivery → one contact on Win8+ and Win7; source-policy
table incl. wide LPARAM; raw ids don't collide across sources, duplicate live Down dropped;
16-contact cap; `cancel_all` (live + lifted, no End, later events dropped); raw Cancel;
batch Move coalescing; lift velocity over the last 100 ms; still release = zero velocity;
wheel / secondary pass-through and bar rejection.

Implementation: fixed `[Option<Contact>; 16]` slots, per-contact 32-sample ring, no heap
beyond the caller's output Vec.
