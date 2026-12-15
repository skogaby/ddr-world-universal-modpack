# Plan: ark_test_menu service
Status: Approved 2026-12-15 (maintainer-directed Amendment 5, R85)
Tests: pure decoders on the real 20260915 / 20250805 bytes (anchors, missing / duplicate /
disagreeing shapes, the global outside the image), pattern parse / match, export names. Sweep:
the three new derived names on every gamemdx; the ark leg reports the test-menu anchors on every
ark. Impl: draw-capture detour (armed by the ark-frame hook), background derivation, ark-frame
snapshot + gated writes.
