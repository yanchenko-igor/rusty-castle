# Internet chess server behavior

**DRAFT; conditional on D-06.** Use approved server profiles and recorded, credential-free local transcripts. `ics-parsing.txt:1-44` explicitly describes version 4.0.2 and fragile parsing; it is historical evidence, not a sufficient modern server contract. No external service availability or account behavior is promised.

### IC-01 — Session and game actions

**B; scope: approved server profiles; depends: D-06.** The application SHALL expose play, observe, examine, seeks/challenges, offers, premove and supported partner/dual-board behavior according to server capabilities; server-authoritative state SHALL determine accepted moves and results. Sources: `doc/xboard.texi:166-177,1049-1072,1107-1165,1785-1973,3042-3174`.

**Scenario S-IC-01:** Replay a seek acceptance, game start, queued premove, server rejection, offer and game end; observe corresponding states, only permitted premove submission and rejected-move recovery. A partner-game fixture SHALL update the intended board and holdings, not the unrelated game.

### IC-02 — Communication and paused inspection

**B; scope: ICS display; depends: D-06.** The application SHALL keep editable command input separate from incoming output, route selected chat messages to their context, and retain inspected history during paused observation until resume. Sources: `doc/xboard.texi:733-770,1094-1099`.

**Scenario S-IC-02:** Begin typing, receive chat and board updates, pause and inspect an older move; observe intact input, correct message context and unchanged inspected position. Resume; observe the latest server position.

### IC-03 — Stream robustness and disconnection

**P; scope: ICS transport; depends: D-06.** The application SHALL produce equivalent game state for differently chunked copies of the same approved transcript, SHALL not interpret chat text as a board update, and SHALL show lost connection without claiming moves delivered. Reconnection/resubmission behavior requires an approved profile. Sources: `ics-parsing.txt:21-44,121-129` (motivation).

**Scenario S-IC-03:** Split a board record across input chunks and include chat containing `<12>`; observe the same authoritative position as the unsplit transcript and no chat-induced board change. Disconnect before sending a move; observe disconnected status and no delivered indication.
