# XBoard rewrite plan — Rust + GTK4/gtk-rs

Implement the complete documented capability inventory through staged releases.
Stages determine delivery order, not a permanently reduced product scope.
Rust and GTK4/gtk-rs are the technology direction; native UCI and CECP are included.

This plan authorizes no application implementation by itself. The specifications
remain draft behavioral contracts until their unresolved decisions are settled.

## Principles

- Preserve documented user outcomes rather than historical internal architecture or exact dialog layouts.
- Maintain the clean-room boundary: use these specifications and independently approved normative references, not original implementation code or unapproved assets.
- Deliver vertical slices with domain behavior, UI, applicable persistence, tests, and documentation together.
- Keep unresolved capabilities visible as specification tasks rather than silently omitting them.
- Apply accessibility and data integrity from the first delivered slice.

## Architecture

```text
GTK presentation
  Board, move tree, clocks, analysis, dialogs, console
                         |
              Commands and view state
                         |
Application layer
  Local play, authoring, engine sessions, tournaments, ICS
                         |
Domain core
  Positions, rules, game tree, clocks, results
                         |
Adapters
  PGN/FEN, engines, server transport, settings, storage
```

- Keep GTK dependencies out of the domain core; widgets project application state.
- Separate accepted game state, pending external actions, and inspected history.
- Represent games as trees, with extensibility for board dimensions, holdings, and promoted identities.
- Share engine-process infrastructure while keeping protocol state machines separate.
- Keep blocking work off the GTK thread; validate the execution model with an integration prototype before choosing additional runtime dependencies.
- Begin with modules and extract crates only when dependency boundaries or reuse justify them.

## Stage 0 — Specification closure and acceptance foundation

- Allocate all 28 existing requirement IDs to stages and acceptance checks.
- Record the Rust/GTK4 and native UCI direction in the relevant decision records.
- Define ordinary-chess rules, PGN/FEN profiles, and legality authority.
- Acquire normative references for native UCI and any selected USI/UCCI profiles.
- Resolve initial platform targets, accessibility targets, asset sourcing, and compatibility policy.
- Create named fixture catalogs for games, files, engines, and ICS transcripts.
- Extend acceptance contracts for selected behavior not fully specified today, particularly native UCI.

**Exit:** Stage 1 outcomes and checks are explicit. Later uncertainties have named resolution tasks and block only the work that depends on them.

## Stage 1 — Local chess and authoring

**Contracts:** GM-01/02, FN-01/02/03, UI-01, and applicable SCP-01, CF-01/02, UI-02/03, PD-01/02 portions.

Build ordinary-chess positions and legality, a minimal GTK board, move entry and
promotion, game-tree navigation, variations and Revert, position editing, tags,
comments, results, PGN/FEN interchange, multi-game append, basic preferences,
launch handling, help, and an installable development package.

**Acceptance:** click, drag, typed and keyboard workflows work; history inspection
does not mutate the live game; supported content survives semantic round trips;
failed/cancelled imports retain accepted state; append preserves earlier games;
persistent preferences exclude volatile selections.

**Outcome:** a usable standalone viewer/editor. Build core and UI incrementally,
not as isolated all-or-nothing layers.

## Stage 2 — Native UCI, CECP, clocks, and engine play

**Contracts:** EN-01/02/03, GM-03, plus protocol-specific acceptance additions.

Build process lifecycle and diagnostics, session identity, separate native UCI
and CECP implementations, negotiation/options, position synchronization,
human–engine and engine–engine play, time controls, odds, pause, adjudication,
rejection handling, interruption, restart, and new-game isolation.

**Acceptance:** deterministic scripted peers cover each protocol; capabilities
gate operations; CECP rejection rolls back correctly; crashed engines become
inactive; stale output cannot affect another search/game; clock tests use
controlled time; sealed-move pause follows the specified behavior.

**Outcome:** reliable engine play with native UCI and CECP.

## Stage 3 — Analysis, study, and training

**Contracts:** EN-04, FN-02/05, applicable UI-02.

Build selected-position analysis, score/depth/PV and history views, annotation,
PV-to-variation conversion, collection filtering/export, clipboard, autoplay,
training, and book/EPD workflows after defining their profiles.

**Acceptance:** analysis remains bound to its position; correct/incorrect guesses
and navigation restrictions follow the training contract; annotation preserves
game structure and metadata; book edits and EPD results obey approved semantics.

## Stage 4 — Variants and extended positions

**Contracts:** GM-04/05, variant-related FN-01/04 and engine behavior.

Define complete normative profiles for the variant inventory. Implement extended
boards/pieces, holdings/drops, promotion identities, alternative endings,
reproducible shuffled starts, variant-aware notation/editing/rendering, and
applicable engine exchange. Resolve native versus adapter-mediated USI/UCCI.

Deliver validated groups. Preserve ICS-only and externally enforced-legality
qualifications; a menu entry or variant name is not evidence of support.

**Acceptance:** every supported profile has setup, action, ending, notation, and
applicable engine fixtures.

## Stage 5 — Matches and tournaments

**Contract:** EN-05.

Build round-robin, gauntlet, cycles, paired openings, approved external Swiss
pairing, saved parameters/results, interruption/recovery, upgrade versus
replacement semantics, and cooperating-instance scheduling/synchronization.

**Acceptance:** reopening restores saved parameters and completed results;
upgrade affects future games; replacement reschedules required earlier games;
write/worker failure follows an explicit recovery policy; cooperating runs
complete each assignment once under the approved synchronization profile.

## Stage 6 — ICS

**Contracts:** IC-01/02/03.

Build approved server profiles and transcript parsing, transport/authentication,
disconnect/reconnect policy, play/observe/examine, chat, seeks, offers, premoves,
and applicable partner-board/server-specific behavior.

**Acceptance:** parsing is chunk-invariant; chat is not mistaken for board data;
server moves/results remain authoritative; output does not overwrite editable
input; live updates preserve history inspection; reconnect does not silently
repeat consequential commands. Use credential-free fixtures before live checks.

## Stage 7 — Compatibility and distribution completion

**Contracts:** FN-04, LG-01/02, remaining CF/PD requirements.

Resolve approved legacy formats/KIF dialects, CLI/config migration, CMail,
pxboard, Zippy and other conditional helpers, remaining platform packages,
associations, translations, resource discovery, licenses, and asset manifests.

Conditional features remain explicit decisions until resolved: neither silently
dropped nor automatically promised. Packaging and accessibility also ship
incrementally throughout earlier stages.

## Dependencies

```text
Stage 0 -> Stage 1 -> Stage 2 -> Stage 3
                  |          -> Stage 5
                  -> Stage 4

Stage 0 + application-state foundations -> Stage 6
Stage 7 work follows its relevant foundations.
```

Variants, tournaments, and ICS may proceed independently once their shared
prerequisites and edit boundaries are stable.

## Verification and completion

Use [acceptance-and-traceability.md](acceptance-and-traceability.md) as the index,
not as an exhaustive test suite. Maintain requirement-to-profile-to-test evidence.

- Domain: deterministic rules, history, variations, and controlled clocks.
- Files: semantic round trips, nonstandard starts, append, malformed/cancelled input.
- Engines: scripted negotiation, rejection, failure, restart, and stale events.
- ICS: transcript chunks, chat/board separation, inspection, and reconnect policy.
- UI: input methods, focus, keyboard/assistive access, and responsiveness.
- Distribution: clean installation, launch, resources, preferences, help, licensing.

A capability is complete only with an explicit profile, observed normal/failure
checks, exercised user workflows, matching help, and recorded platform, fixture,
observation, and deviation evidence. Unsupported selections must fail clearly.

## First implementation slice

After Stage 0 resolves its blockers: open the application, display an
ordinary-chess position, enter a legal move, navigate backward/forward, and save
and reload without semantic loss. This validates the core/UI/file boundaries
early while retaining full inventory coverage as the destination.
