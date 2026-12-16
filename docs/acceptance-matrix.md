# Desktop acceptance checklist

Use the same **packaged source revision** on Windows x64, macOS (record actual CPU architecture), and Fedora (record desktop, and whether it is Wayland or X11). A cloud build or a synthetic OCR run is not a live device pass. Keep raw captures and transcripts out of logs and the repository. Use disposable fixtures only.

Seam keeps running when explicitly minimized. A shortcut requests one capture; **Capture in 3s** gives the operator three seconds to focus the intended window and requests one capture, not a loop. On Wayland use the system chooser if required. Minimize does not start recording, Quit exits, and nothing is executed or sent from a review.

| ID | Evidence required | Windows | macOS | Fedora |
|---|---|---|---|---|
| 01 | Install the packaged revision; record checksum and OS build | Pending | Pending | Pending |
| 02 | Launch offline, with the approved local runtime and model; Local reader appears | Pending | Pending | Pending |
| 03 | Hotkey from a different focused app triggers one capture; repeat while minimized and check released state on Quit | Pending | Pending | Pending |
| 04 | Capture only the intended window at two scale settings; repeat via explicit countdown and distinguish it from hotkey latency | Pending | Pending | Pending |
| 05 | Denial, unavailable source or chooser cancellation fails safely without broadening capture | Pending | Pending | Pending |
| 06 | Escape cancels a countdown/review; no copy or save | Pending | Pending | Pending |
| 07 | A new request supersedes the earlier result and rejects stale approvals | Pending | Pending | Pending |
| 08 | Matched synthetic Git typo in a real terminal produces correct read-only review; also spot-check Notepad/editor and an IDE terminal | Pending | Pending | Pending |
| 09 | Mismatched, incomplete, stale, or unsafe Git input abstains; no auto-run or clipboard write | Pending | Pending | Pending |
| 10 | Visible PDF table matches both expected matrices, including blanks, decimals, negatives and leading zeros | Pending | Pending | Pending |
| 11 | Review then explicitly approve TSV copy/save; cancellation and existing-file replacement never write | Pending | Pending | Pending |
| 12 | Offline mail fixtures produce editable grounded drafts and never send | Pending | Pending | Pending |
| 13 | Blank, unreadable and competing input returns a safe fallback | Pending | Pending | Pending |
| 14 | Correct terminal review within 1,500 ms per packaged hotkey run | Pending | Pending | Pending |
| 15 | Complete PDF grid within 1,500 ms per packaged hotkey run | Pending | Pending | Pending |
| 16 | Grounded editable reply within 1,500 ms per packaged hotkey run | Pending | Pending | Pending |

Use [demo fixtures](demo.md) and the [latency protocol](verification.md): report cold runs separately, then at least ten consecutive warm runs per workflow and platform. Record median, p95, max, and every miss. An incorrect, partial, or missing result is a miss regardless of timing. A countdown or chooser is not a one-shortcut pass. Never infer zero network traffic from offline launch alone.
