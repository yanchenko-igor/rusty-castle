# Interaction and accessible operation

**DRAFT.** Preserve outcomes without mandating widget layout or toolkit. Blindfold chess is a game display option, not proof of accessibility. Historical Windows speaking support does not establish Linux parity.

### UI-01 — Move entry and command access

**B; scope: board interaction.** The application SHALL support click-click and drag moves, promotion selection, applicable holdings drops and typed move/position navigation. Frequently used commands SHOULD have keyboard access. Sources: `doc/xboard.texi:123-188`.

**Scenario S-UI-01:** Enter the same legal move using click-click, drag and typing from identical starts; observe identical resulting positions. Type a move number while viewing a game; observe that historical position. Enter a FEN in position-edit mode; observe that setup.

### UI-02 — Presentation and inspection

**B; scope: approved views/options.** The application SHALL offer orientation control and selected board/piece/color/sound preferences, move history, evaluation, engine output and game-list inspection. Display changes SHALL not change game content. Sources: `doc/xboard.texi:648-729,826-944,1432-1659,2285-2313`.

**Scenario S-UI-02:** Flip and resize a loaded board, change a supported theme and inspect history/evaluation; observe the same saved game and coherent selected-move views. Disable sounds and perform an event assigned a sound; observe no sound playback.

### UI-03 — Inclusive operation

**P; scope: shipped workflows; depends: D-03, D-10.** The application SHOULD enable keyboard-only operation of core workflows, expose names/state/focus to approved assistive technology, and offer non-color-only status cues and readable contrast choices. Sources: `doc/xboard.texi:179-188,1505-1510`; `NEWS:401-406` (motivation only).

**Scenario S-UI-03:** Without a pointer, open a game, enter a move, choose promotion, navigate and save; observe completion and visible focus. With the selected screen reader, inspect square/piece, turn, clock, dialog error and connection status; observe meaningful announcements. In a non-color-dependent presentation, distinguish selection, check and errors. Exact assistive-tool/contrast targets await D-10; no baseline accessibility certification is claimed.
