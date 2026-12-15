# Files, notation, and authoring integrity

**DRAFT.** Round trips compare semantic game content, not byte identity. Each approved dialect needs bounded positive and negative fixtures before implementation claims.

### FN-01 — Game and position interchange

**B; scope: PGN/FEN baseline; depends: D-04, D-07.** The application SHALL load indexed games and positions, allow editing tags/comments/alternatives, retain that content, export the actual nonstandard start, and append saved games without replacing earlier records. Variant tags and drop notation SHALL follow the selected dialect. Sources: `doc/xboard.texi:281-358,491-526`.

**Scenario S-FN-01:** Load a legal nonstandard-start PGN, save, reopen, and traverse the line; observe the same start, moves, annotations and result. Append a second game; observe both games selectable. Exact accepted tag ordering and permissive parsing beyond this baseline await D-07.

### FN-02 — Browsing and transfer

**B; scope: game collections/clipboard.** The application SHALL show a multi-game list, allow documented filtering/selection and configurable autoplay, transfer game text and position text through the clipboard, and export selected games. Sources: `doc/xboard.texi:281-289,359-362,392-424,2126-2224`.

**Scenario S-FN-02:** Open a tagged two-game collection, filter to one game, export selection, and reopen; observe only that game. Copy its position, paste into a local board, and observe matching position state. Set autoplay disabled and load; observe the start position. Set instant autoplay and reload; observe the final position.

### FN-03 — Failed and cancelled operations

**P; scope: all imports/exports.** The application SHALL report malformed/unsupported input and failed writes; cancelling a chooser or rejecting an import SHALL retain the previously accepted game. It SHOULD preserve an existing destination on failed replacement. Source: `doc/xboard.texi:281-358` (motivation; atomic failure behavior is new).

**Scenario S-FN-03:** With an edited game open, cancel loading, then attempt malformed input; observe unchanged accepted game and an error for the malformed input. Attempt a save to an unwritable destination; observe failure, never a success indication. Replacement-failure fixtures SHALL check existing content preservation if the SHOULD is adopted.

### FN-04 — Legacy and KIF dialects

**C; scope: optional imports; depends: D-07, D-09.** If approved, the application SHALL distinguish supported old game/diagram formats and a specified KIF dialect, with explicit unsupported-input feedback. Sources: `doc/xboard.texi:297-299,317-358,4694-4696`; `NEWS:33-42`.

**Scenario S-FN-04:** Import one agreed fixture per enabled dialect and inspect setup/moves; observe profile-correct content. Import an excluded dialect; observe rejection. The manual's algebraic-only statement conflicts with later KIF news; neither establishes complete KIF coverage.

### FN-05 — Books and EPD

**B, conditional selection; scope: approved tools; depends: D-09.** The application SHALL create Polyglot books from selected games with chosen depth, edit position move weights explicitly, and evaluate EPD best/avoid moves as win/loss, otherwise draw. Sources: `doc/xboard.texi:363-376,528-540,2605-2620`.

**Scenario S-FN-05:** Build a book from a selected line at a chosen depth, edit and save a weight, reopen and observe it retained. Feed separate best, avoid and other-move EPD fixtures; observe win, loss and draw respectively, with reported solving time.
