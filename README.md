# Rusty Castle

Rusty Castle is a GTK4 desktop chess application for playing, analysing, and
reviewing games with UCI engines. It is written in Rust and stores finished
games and engine reviews in a local SQLite database.

- **Product:** Rusty Castle
- **Crate / binary:** `rusty-castle`
- **Application ID:** `io.github.yanchenko_igor.RustyCastle`
- **Repository (target):** [github.com/yanchenko-igor/rusty-castle](https://github.com/yanchenko-igor/rusty-castle)
- **Source license:** MIT
- **Binary license:** GPL-3.0-or-later when built with Shakmaty; see [docs/LICENSING.md](docs/LICENSING.md)

See [docs/RELEASE.md](docs/RELEASE.md) for branding decisions and the release
checklist. The sections below are the implementation specification and the
development scaffold that guided the app.

## Implementation specification

## Standalone package

This directory contains specifications and an initial Rust scaffold. Reading the specifications requires no XBoard checkout, source code, build tools, or application assets.

Historical citations such as `doc/xboard.texi:123-135` and `engine-intf.html:427-499` refer to the original XBoard repository at commit `6c0da5606ea6e49289b03ad51c324f1e9c0f12e5`. They are provenance references, not paths expected to exist in this project. Original manuals and code are intentionally not bundled. The previous `doc/gtk3-port.org` plan is likewise not part of this package or its requirements.

Standalone does not mean implementation-complete: the decisions in [scope.md](scope.md), normative variant rule profiles, protocol profiles, and concrete acceptance fixtures still need to be resolved or supplied. Requirements must not be inferred from unavailable historical citations. Expand approved behavior into this package before delegating implementation that depends on missing detail.

**Implementation note.** The application is implemented and covered by the test suite. This section records the original behavioral specification and the decisions behind it.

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

### Arch Linux

A local PKGBUILD is in `packaging/arch/`:

```sh
cd packaging/arch
makepkg -si
```

It builds the current committed checkout. For an AUR/release package, point the
source at the GitHub release tarball instead; see [docs/RELEASE.md](docs/RELEASE.md).

Online play needs the optional Tailcat CLI from AUR:

```sh
yay -S tailcat
```

### Online play

Online play uses the optional [Tailcat](https://tailcat.dev/) CLI. Install it
from AUR:

```sh
yay -S tailcat
```

On the **Identities** screen, generate one local identity, keep its address
private, then add contacts by nickname and address. Toggle **Online** to accept
tunnels, and choose a contact to send a challenge. Incoming challenges show
whether the challenger is in the contact list and require explicit acceptance.
Online games currently support Standard and Chess960 and use the variant, time
control, and side selected on the Play tab.

While a game connection is open, use the **Messages** screen to chat with your
opponent. Chat history is stored per peer address in the private online data
directory and is capped at 500 lines per conversation.

Tailcat uses the public DERP relays by default; no Tailscale account or root
access is required.

For testing two local instances, give each a separate config/data directory and
allow multiple GTK application instances:

```sh
XDG_CONFIG_HOME=/tmp/rc-a XDG_DATA_HOME=/tmp/rc-a-data \
  RUSTY_CASTLE_MULTI_INSTANCE=1 RUSTY_CASTLE_ONLINE_LOCAL_PORT=41000 cargo run

XDG_CONFIG_HOME=/tmp/rc-b XDG_DATA_HOME=/tmp/rc-b-data \
  RUSTY_CASTLE_MULTI_INSTANCE=1 RUSTY_CASTLE_ONLINE_LOCAL_PORT=41001 cargo run
```

The local Tailcat listener otherwise uses an ephemeral loopback port, which is
already unique per instance.

For online diagnostics, run with:

```sh
RUSTY_CASTLE_ONLINE_DEBUG=1 cargo run 2>online-debug.log
```

That writes `[online]` lines for connections, challenges, messages, and game
transitions to stderr. Normal runs stay silent.

### Continuous integration

GitHub Actions runs [`.github/workflows/ci.yml`](.github/workflows/ci.yml) and
Forgejo runs [`.forgejo/workflows/ci.yaml`](.forgejo/workflows/ci.yaml) on pushes
and pull requests. Both use an Arch Linux container, install GTK4/SQLite and
Rust, then check formatting, run clippy, the full test suite, and a release
build.

### Implemented

- Ordinary-chess rules via Shakmaty (GPL-3.0-or-later), behind the domain boundary
- Click-to-move with legal-move highlighting, typed UCI/SAN entry
- Promotion picker including underpromotion
- Move list with click-to-inspect and first/previous/next/last navigation
- Keyboard navigation (arrows, Home, End)
- Variations: playing from history branches without altering the main line; Revert discards the branch
- Position editing mode (click cycles pieces), side-to-move flip
- PGN open/save with semantic round trips and nonstandard starts
- Multi-game collections with a game selector, filtering, and export
- Chess variants: Chess960 with random starts, Atomic, Antichess, King of the Hill, Three-check, Crazyhouse, Racing Kings, and Horde
- Engine play over UCI and CECP subprocesses; UCI_Chess960 is enabled automatically for Chess960 games
- Engine analysis: score, depth, and principal variations bound to their position
- Move annotations: comments and numeric annotation glyphs
- Training mode: guess the move with navigation disabled
- Play setup: human or computer opponent, White/Black/Random side with a flipped board, and bullet/blitz/rapid/daily time-control presets; Start game launches the engine and clock
- Clocks: incremental and per-move, stopping on game end; timeouts end the game immediately and are recorded in history; reviews replay the clock after each inspected move
- Engine presets: named UCI configurations with separate defaults for analysis and computer opponents, an in-place handshake test, and automatic option discovery; the Engines screen works without the board
- Online play over tailcat: one saved identity, named contacts, incoming challenge approval, Standard and Chess960, and in-game chat via the Messages screen; requires the optional `tailcat` AUR package
- Engine command, depth, and UCI option values persisted across sessions
- Game history, moves, and reviews stored in a local SQLite database; PGN import/export preserved
- Board coordinates and single-instance application
- Dark studio theme: amber accent, slate board, rounded cards, symbolic navigation
- Cburnett vector pieces for both colours, including detail lines and eyes
- Engine-vs-engine tournaments with round-robin, cycle, and gauntlet formats

### Not yet implemented

- ICS play
- Opening books and EPD suites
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
