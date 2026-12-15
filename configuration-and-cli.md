# Configuration, launch behavior, and optional helpers

**DRAFT.** Compatibility is behavioral only where approved. A new executable name, argument grammar, settings format or storage location requires a decision, not an accidental promise.

### CF-01 — Persistent versus session settings

**B; scope: preferences; depends: D-07.** The application SHALL distinguish persistent preferences from volatile engine/variant selections, support explicit saving and optional save-on-exit, and restore persistent values after restart. Sources: `doc/xboard.texi:192-206,2315-2358`.

**Scenario S-CF-01:** Change a persistent display preference and volatile engine/variant selection, save, restart; observe the preference restored without the session selections being newly persisted. Explicit configured defaults remain distinguishable from session changes.

### CF-02 — Deterministic launch configuration

**B; scope: approved CLI/config compatibility; depends: D-07.** The application SHALL document argument precedence, included settings and save destinations, launch selected game/position/tournament files, and resolve documented search-directory behavior if retained. Sources: `doc/xboard.texi:2444-2459,3516-3545,4191-4218,4665-4673`.

**Scenario S-CF-02:** Under an approved legacy profile, include a settings file between conflicting arguments; observe the later value winning and the specified save destination used. Open a single `.fen` argument; observe position loading rather than game interpretation. Unknown or malformed arguments SHALL produce explicit diagnostic feedback (proposed improvement).

### LG-01 — Correspondence mail

**C; scope: optional CMail; depends: D-09.** If included, the application SHALL load incoming correspondence, permit move preparation and explicit sending, and SHALL not send on exit alone. Sending from an inspected historical position SHALL be unavailable. Sources: `doc/xboard.texi:4809-4822,4878-4890,4915-4952`.

**Scenario S-LG-01:** Load a local incoming-message fixture, prepare a move, exit without Mail Move; observe no invocation of the mail fixture. Reopen and explicitly send from the current position; observe one outgoing message. Navigate backward; observe sending unavailable.

### LG-02 — Piped input and engine-on-server automation

**C; scope: optional pxboard/Zippy outcomes; depends: D-06, D-09.** If approved, piped game input SHALL open as a game; server automation SHALL be explicitly enabled rather than active by default. Sources: `doc/xboard.texi:108-112`; `zippy.README:5-13,53-63`.

**Scenario S-LG-02:** Feed approved game text through a local helper fixture; observe the game loaded. Start a server profile without automation opt-in; observe no autonomous engine replies. Zippy's historical experimental status is not a rewrite quality target.
