# UI refactor — Chess Studio

The current window grew by accretion: every feature added a button to one
sidebar until it held file actions, engine launch, clocks, analysis, comments,
variants, collections, tournaments, and navigation. This branch replaces that
with a small, deliberate structure.

The prototype in `design/` is inspiration for layout and tone, not a
specification to copy.

## Problem

- One sidebar carries nine unrelated control groups.
- Tournament state is spread across four places, which produced repeated bugs.
- The board competes with chrome for attention.
- Nothing indicates what mode you are in.

## Principles

1. **One mode at a time.** Play, Analyze, and Engines are separate views, not
   stacked panels. The mode is always visible.
2. **The board is the interface.** Chrome stays at the edges; the board keeps
   the largest area and a fixed aspect ratio.
3. **One owner per concern.** A single `TournamentRun` owns a tournament game,
   its progress, and its lifecycle. Cancel, restart, and leave are its methods.
4. **Progressive disclosure.** Rare actions live behind a menu or a secondary
   panel, not on the main surface.
5. **Keyboard first.** Every action reachable without the mouse.

## Structure

```text
┌────┬──────────────────────────────────────────────────────────┐
│    │  header: mode title · primary action · overflow menu     │
│ 72 ├──────────────────────────────────────────────────────────┤
│ px │                                                          │
│ nav│   board area (fixed ratio)      │   context panel         │
│    │                                 │   (mode-specific)       │
│    │                                 │                         │
│    ├──────────────────────────────────────────────────────────┤
│    │  move strip: ⏮ ◀ ▶ ⏭   ·   move list (horizontal)        │
└────┴──────────────────────────────────────────────────────────┘
```

- **Left rail (72 px):** three destinations — Play, Analyze, Engines — plus
  the app mark. Nothing else.
- **Header:** the current mode's title, one primary action, and an overflow
  menu for import/export/settings.
- **Board:** fixed square, centred, with an optional evaluation bar.
- **Context panel:** belongs to the mode. Play shows clocks and opponent;
  Analyze shows engine output; Engines shows the engine list.
- **Move strip:** navigation and the move list, always in the same place.

## Modes

### Play

- Opponent, side, time control, starting position — chosen before the game.
- During a game the panel shows clocks and the opponent; the header's primary
  action becomes Resign.
- Tournament games appear here, not in a separate surface. A tournament banner
  states the round and offers Cancel.

### Analyze

- Engine output: evaluation, depth, best line, principal variations.
- Move list with click-to-jump.
- Import PGN/FEN and export live in the overflow menu.

### Engines

- Installed engines with status.
- Add an engine: locate, handshake, confirm.
- Per-engine options.

## Tournament ownership

Replace the four scattered pieces with one type:

```rust
pub struct TournamentRun {
    tournament: Tournament,
    progress: Progress,
    game: Option<InteractiveGame>,
}

impl TournamentRun {
    pub fn start(&mut self) -> Result<(), Error>;
    pub fn play_next(&mut self) -> Result<Outcome, Error>;
    pub fn play_human_move(&mut self, text: &str) -> Result<(), Error>;
    pub fn cancel(&mut self);
    pub fn is_active(&self) -> bool;
}
```

The UI holds `Option<TournamentRun>`. Leaving a tournament is `cancel()`, which
shuts down engines and clears state in one place. This removes the class of bug
where one exit path forgot to clean up.

## Visual language

Taken from the prototype as direction, not as fixed values:

- Dark neutral surfaces with a single warm accent for the active state.
- One board theme at a time, chosen in settings.
- Monospace for clocks, evaluation, and engine output.
- Coordinates inside the squares, low contrast.
- Last move highlighted; selected square ringed.

## Migration

1. Introduce `TournamentRun` and move tournament state into it. No UI change.
2. Split the window into rail, header, board, panel, and move strip.
3. Move each existing control into its mode.
4. Delete the old sidebar.

Each step keeps the application working.

## Out of scope

- New features. This branch changes structure and presentation only.
- The prototype's simulated data and placeholder interactions.
