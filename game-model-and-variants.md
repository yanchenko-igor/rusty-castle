# Games, positions, clocks, and variants

**DRAFT.** These are observable model concepts, not prescribed classes or storage structures: a position includes board, side to move, relevant rights and holdings; a game includes its start, move history, alternatives, metadata and result. Displaying history need not change the live game.

### GM-01 — Local moves

**B; scope: approved rule profiles; depends: D-04.** The application SHALL accept legal local moves, including promotion choices, castling and drops where applicable; engine selection SHALL gate variants by advertised support. Sources: `doc/xboard.texi:123-135,267-280`.

**Scenario S-GM-01:** From an approved promotion position, select an underpromotion; observe the chosen piece and correct next side. With an engine advertising only normal chess, request an unsupported variant; observe it unavailable.

### GM-02 — Editing and history

**B; scope: local authoring/viewing.** The application SHALL allow moves for either side without running clocks, navigation through history, arbitrary position setup, and returning from a selected variation to the prior line. Local editing SHALL not send ICS edits. Sources: `doc/xboard.texi:302-308,425-489`.

**Scenario S-GM-02:** Load a game containing an alternative, enter it, step forward, then Revert; observe the original line restored. Enter local edit mode during an ICS session and change a square; observe no server-edit command.

### GM-03 — Time and outcome policy

**B; scope: local timed games; depends: D-04.** The application SHALL expose classical sessions, increments, fixed-per-move limits, time odds, and configured adjudication. Pause SHALL distinguish local human-turn clock stoppage, a sealed engine move, and file autoplay stoppage. Sources: `doc/xboard.texi:1080-1103,1661-1782`.

**Scenario S-GM-03:** Configure an increment, complete a move, and observe its addition. Pause during the engine's turn; observe its clock run until its move, both clocks then stop, and the hidden move appear on resume. Exercise each approved adjudication rule at its boundary; observe the configured result rather than an unrelated ordinary-chess default.

### GM-04 — Named variant profiles

**B inventory; scope: variant candidates; depends: D-04, D-06.** The product SHALL identify profile status for: normal, wildcastle, nocastle, fischerandom, bughouse, crazyhouse, losers, suicide, giveaway, twokings, kriegspiel, atomic, 3check, shatranj, xiangqi, shogi, capablanca, gothic, caparandom, janus, courier, falcon, berolina, cylinder, knightmate, super, makruk, asean, spartan, great, grand, lion, elven, chu, fairy and unknown. Baseline bughouse/kriegspiel are ICS-only; berolina/cylinder require legality testing off. Source: `doc/xboard.texi:4228-4296`.

**Scenario S-GM-04:** Inspect the variant catalog; observe approved, partial and unsupported statuses. Request local bughouse under baseline restrictions; observe refusal. A support claim requires a normative profile covering setup, legal moves, captures, promotion, castling/drops, terminal/draw rules and notation, with corresponding examples; exotic rules are not inferred here.

### GM-05 — Extended positions

**B; scope: approved engine-defined/shuffle variants; depends: D-04, D-05.** The application SHALL represent supported board dimensions, holdings, piece identities/promoted forms, and fixed or randomized starts without silently converting to ordinary chess. Sources: `doc/xboard.texi:241-266,4283-4369`; `engine-intf.html:1554-1584`.

**Scenario S-GM-05:** Supply an approved nonstandard engine setup with holdings and a promoted piece; observe the dimensions and identities retained. Start twice with the same fixed shuffle number; observe identical starts. Random mode SHALL select from that profile's allowed starts, without a promised statistical distribution.
