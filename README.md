# Fresh implementation behavioral specification

## Standalone package

This directory contains specifications and an initial Rust scaffold. Reading the specifications requires no XBoard checkout, source code, build tools, or application assets.

Historical citations such as `doc/xboard.texi:123-135` and `engine-intf.html:427-499` refer to the original XBoard repository at commit `6c0da5606ea6e49289b03ad51c324f1e9c0f12e5`. They are provenance references, not paths expected to exist in this project. Original manuals and code are intentionally not bundled. The previous `doc/gtk3-port.org` plan is likewise not part of this package or its requirements.

Standalone does not mean implementation-complete: the decisions in [scope.md](scope.md), normative variant rule profiles, protocol profiles, and concrete acceptance fixtures still need to be resolved or supplied. Requirements must not be inferred from unavailable historical citations. Expand approved behavior into this package before delegating implementation that depends on missing detail.

**DRAFT for product approval — unimplemented; no runtime verification.** This package covers the entire application's behavioral surface. Coverage is an inventory for decisions, not approval to ship every feature in release 1.

“Clean room” here means a fresh implementation informed by existing behavior, documentation, and source inspection, without copying implementation code. It does **not** mean formal legal clean-room isolation or establish legal independence. Asset reuse requires a separate decision. No language, toolkit, platform, architecture, or implementation work is approved.

## Development scaffold

The selected direction is Rust with GTK4/gtk-rs. The project is a working
desktop chess application with a headless-testable core.

```text
src/
├── domain/          # Shakmaty-backed positions, rules, editing
├── application/     # Session commands, history, variations, engine sessions
├── adapters/        # FEN, PGN, engine processes, preferences
└── presentation/    # GTK4 window, board rendering, input
```

Run `cargo run` to launch the application. Run `cargo test` for the suite and
`cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` for hygiene.

### Implemented

- Ordinary-chess rules via Shakmaty (GPL-3.0-or-later), behind the domain boundary
- Click-to-move with legal-move highlighting, typed UCI/SAN entry
- Promotion picker including underpromotion
- Move list with click-to-inspect and `|<` `<` `>` `>|` navigation
- Keyboard navigation (arrows, Home, End)
- Variations: playing from history branches without altering the main line; Revert discards the branch
- Position editing mode (click cycles pieces), side-to-move flip
- PGN open/save with semantic round trips and nonstandard starts
- Multi-game collections with a game selector, filtering, and export
- Engine play over UCI and CECP subprocesses
- Engine analysis: score, depth, and principal variations bound to their position
- Move annotations: comments and numeric annotation glyphs
- Training mode: guess the move with navigation disabled
- Play setup: human or computer opponent, White/Black/Random side with a flipped board, and bullet/blitz/rapid/daily time-control presets; Start game launches the engine and clock
- Clocks: incremental and per-move, stopping on game end
- Engine command, depth, and UCI option values persisted across sessions
- Game history, moves, and reviews stored in a local SQLite database; PGN import/export preserved
- Board coordinates and single-instance application
- Dark studio theme: amber accent, slate board, rounded cards, symbolic navigation
- Cburnett vector pieces for both colours, including detail lines and eyes

### Not yet implemented

- Engine-vs-engine play and side selection
- Opening books and EPD suites
- Variants, tournaments, ICS
- Drag-and-drop input

See [PLAN.md](PLAN.md) for staged delivery.

## Reading order

1. [Scope and decisions](scope.md): approve boundaries before choosing technology.
2. [Capability matrix](capability-matrix.md): check application-wide coverage.
3. Domain contracts: [game model](game-model-and-variants.md), [files](files-and-notation.md), [engines](engines-and-protocols.md), [ICS](ics.md), [configuration](configuration-and-cli.md), [interaction](interaction-and-accessibility.md), [distribution](platforms-and-distribution.md).
4. [Acceptance and traceability](acceptance-and-traceability.md): identify required evidence.

## How to interpret requirements

Each numbered requirement is a behavioral contract with its own source and acceptance scenario. **B** means documented baseline, **P** means proposed improvement, and **C** means conditional legacy capability. All are draft, unimplemented, and unverified. SHALL is mandatory **if that requirement is approved for the target release**; SHOULD allows an explicitly recorded product exception. Scenarios describe future observations, not executed tests. Sources are repository-relative `path:line-range` references at baseline `6c0da560`; proposed requirements cite motivation, not proof of existing behavior.

Decision IDs identify unresolved policy. Cross-links to the acceptance index are intentionally centralized to keep review short. Manuals take precedence over inferred implementation details; conflicts remain open. `doc/gtk3-port.org` is a separate plan, not rewrite scope authority.
