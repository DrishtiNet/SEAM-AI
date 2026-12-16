# Desktop acceptance checklist

Use the same **packaged source revision** on Windows x64, macOS (record actual CPU architecture), and Fedora (record desktop, and whether it is Wayland or X11). A cloud build or a synthetic OCR run is not a live device pass. Keep raw captures and transcripts out of logs and the repository. Use disposable fixtures only.

Seam stays running when closed or minimized. The shortcut requests one immediate capture; Wayland can use the system chooser. Background mode does not record the screen. Quit exits.

| ID | Evidence required | Windows | macOS | Fedora |
|---|---|---|---|---|
| 01 | Install the packaged revision; record checksum and OS build | Pending | Pending | Pending |
| 02 | Launch offline, with the approved local runtime and model; Local reader appears | Pending | Pending | Pending |
| 03 | Hotkey from a different focused app triggers one capture; repeat while minimized and check released state on Quit | Pending | Pending | Pending |
| 04 | Capture only the intended window at two scale settings; record Wayland chooser or permission delay separately from processing | Pending | Pending | Pending |
| 05 | Denial, unavailable source or chooser cancellation fails safely without broadening capture | Pending | Pending | Pending |
| 06 | Escape cancels capture/review; no copy or save | Pending | Pending | Pending |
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

Use [demo fixtures](demo.md) and the [latency protocol](verification.md): report cold runs separately, then at least ten consecutive warm runs per workflow and platform. Record median, p95, max, and every miss. An incorrect, partial, or missing result is a miss regardless of timing. A chooser-only run is not a one-shortcut pass. Never infer zero network traffic from offline launch alone.

## Machine-check the recorded matrix

Keep the evidence ledger outside Git. Run `python -B scripts/check_acceptance.py path/to/ledger.json`.
The JSON has one full `commit` and a `platforms` object keyed by `windows`, `macos`, and
`fedora`. Each platform records the same `commit`, its own `artifact_sha256`, and `cases` keyed
`01` to `16`. A passing case needs `status: "pass"`, `source: "native"`, and an `evidence` ID
that points to an actual result without containing private data. For cases 14–16, include
`cold` and `warm` arrays of samples, each with integer `ms` and boolean `correct`.
A missing, failed, slow, incorrect, or non-native case cannot pass the ledger check.
The checker verifies the recorded gate structure, not the truth of its evidence.
