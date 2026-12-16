# Verifying the desktop build

**Pending:** no measured laptop results or independent privacy attestations are bundled here. The targets are not verified. A successful build, passing unit tests, offline OCR on images, or a quiet network icon cannot establish those claims. These checks are **operator procedures**, not part of Seam. Nothing here needs a real inbox, a personal screen, credentials or a cloud model.

## Record the exact run

Follow the [setup guide](../README.md) and [demo inputs](demo.md). On a clean, disposable local profile start the packaged app, not the dev server. Keep the package hash and build revision with the evidence. Repeat for each OS, architecture, compositor and inference backend. Use separate profiles for first launch with and without connectivity.

| Run ID | Commit, package SHA-256 | OS/build, desktop, portal, webview | CPU, RAM, GPU/accelerator used | Power mode, scaling, Hz | OCR, classifier & model hashes | Terminal, PDF, mail versions |
| --- | --- | --- | --- | --- | --- | --- |
| Pending | — | — | — | — | — | — |

Record permission setup (including human wait), model initialization and first readiness separately. On each platform try denial, retry, revocation, a held shortcut, remapping/conflict, cancellation, two scales and moving the source between displays. Check that an unavailable or protected source never causes a broader fallback capture. Record any manual chooser or unsupported shortcut rather than treating a manual trigger as a hotkey. With copies of the package, also exercise a path containing spaces, a read-only installation, a missing model, and no developer caches. Note OS prerequisites and any contacts by an installer separately from runtime.

## #14 · Shortcut to visible result

1. Use a real terminal, local PDF viewer and offline mail viewer. Show only one synthetic example at a time. Run the packaged CPU path first. Do not combine hardware profiles, different builds, synthetic image fixtures, developer mode or accelerated runs in one CSV.
2. For each task start a fresh app process, then trigger the shortcut for the first time (**cold**; describe any preloading). Include at least one cold attempt and ten consecutive **warm** attempts per task, alternating A/B and changing an input. Do not drop a slow or failed attempt. If permission or setup happens after the shortcut, **leave that wait in the total** and annotate separately. For setup before the shortcut, report that cost separately.
3. Check the entire result against [the acceptance checks](demo.md). Count wrong answers, missing rows, incomplete drafts, timeouts and unknown results on supported inputs as failures. A correct suggestion must be present without a manual fix. Do not approve an incorrect result.
4. Record five stage durations and the total as displayed. The intended clock is a single Rust monotonic interval from the shortcut callback, through capture, OCR, routing and action, ending on receipt of the UI's post-commit second animation-frame acknowledgement. The final interval includes webview/IPC latency. Confirm that the implementation in the tested revision uses those boundaries. The UI acknowledgment is a **presentation proxy**, not a timestamp from the display: compositor delay, throttled frames, occlusion and the return trip can change it. Verify the complete result is actually on screen and interactive, not a spinner. Cross-check close calls with a high-frame-rate external recording of the synthetic desktop only. Report refresh rate, frame uncertainty, any lag and the method; never splice clocks. An uncertain result crossing 1,500 ms stays unresolved.
5. Separately record optional approval wait after presentation and total time from the same shortcut through the successful local write. Do not subtract the human wait from the primary metric. Record cancelled/failed writes and reasons in a separate sanitized journal, **not** as completed writes.

### Operator ledger

Enter one row per observed attempt in a local CSV **outside the repository**, including failures. Use this exact header (no screen contents, paths, screenshots, timestamps, clipboard payloads or notes in the CSV):

~~~csv
id,source,backend,task,phase,variant,outcome,capture_ms,ocr_ms,routing_ms,action_ms,render_ms,total_ms,operation,approval_wait_ms,through_write_ms
~~~

- `id`: consecutive integers starting at 1. `source`: `packaged` for live apps or `fixture` for nonqualifying fixtures. `backend`: `cpu` or `accelerated`.
- `task`: `terminal`, `table`, `email`. `phase`: `cold`, `warm`. `variant`: `A`, `B` or `changed`. `outcome`: `correct`, `wrong`, `partial`, `missing` or `error`.
- Durations are nonnegative whole milliseconds. Use differences of rounded-up cumulative timestamps so all five durations sum exactly to the rounded-up total. Leave all six durations empty if no measurable result was presented; never enter zero for a timeout. A total of 1,500 ms is **not** below the limit.
- `operation`: `none` if no successful write; both remaining fields blank. For `copy` or `save` (tables only for save), enter approval wait and the elapsed time through the write. If the build doesn't expose them, flag the evidence gap rather than inventing values.

From the checkout with Python 3.10+ (on Windows use `py -3` instead of `python3`):

~~~sh
python3 -B -m unittest discover -s tests -p "test_evidence.py"
python3 -B scripts/evidence.py bench /path/to/runs.csv
~~~

The first command tests only the reporter and marker checker. The second summarizes the operator's input, not autonomous benchmark measurements. Exit 2 means invalid data, 1 unresolved (including any fixture set), 0 within recorded numeric bounds. No exit code validates source, model identity or actual presentation. Report all failed attempts. Latency statistics cover all timed attempts, including timed failures; a timeout still counts as a miss without being assigned an invented duration. Median uses the middle value or mean of the two middle values; p95 uses rank `ceil(0.95 × n)`. Misses are the union of failures and elapsed times ≥1,500 ms. Save each miss ID and slowest breakdown. Profile the slowest stage, change one factor, then rerun the entire matrix under the same conditions. Never replay a result.

| Platform/run | Workflow | Cold / warm attempts | Timed | Median / p95 / max ms | Failures | Miss IDs & slowest stages | Approval wait / through write | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Pending | Terminal | — | — | — | — | — | — | Unmeasured |
| Pending | PDF table | — | — | — | — | — | — | Unmeasured |
| Pending | Mail | — | — | — | — | — | — | Unmeasured |

Use separate rows for each phase and run when recording observations. Keep per-OS coverage in the [progress log](progress.md).

## #15 · Independent runtime network check

Use an isolated, approved test device and preconfigured passive monitors. No production credentials, other open apps, personal desktop, service accounts or private network traffic. Do not enable privileged tracing, alter firewall rules or install a driver just to complete a row. Ask the lab operator for an appropriately configured test host if needed.

1. Start trace **before launch**, with the network available. Validate the observer with a separate known benign client against an approved local lab endpoint: perform an uncached test lookup and a short transfer, then an expected failed connection. Verify that the tool sees the right process, query, attempt and actual transmitted bytes. Exclude that control window from results. A missed control is a gap, not a zero.
2. Identify Seam and every helper by process ID, parent, start time and executable. Include webview, renderer, network services, model, workers and delegated resolver activity; watch for short-lived or reparented helpers and PID reuse. Idle for 60 seconds, exercise permission denial and grant, all three tasks, replacement, cancellation, one approved export, dismissal and quit. Observe until helpers exit plus 30 seconds. Note background survivors.
3. Repeat in a fresh profile on an externally isolated lab network with egress blocked by the lab. Validate the blocked control separately. Record **attempts** including failures and DNS, distinct from TCP/UDP connections and **actual outbound bytes**. No bytes reaching the internet does not mean no attempted traffic. Loopback is network traffic: record it separately; a Unix socket or named pipe is IPC, but delegated DNS still counts.
4. Use an independent interface or gateway observer for transmitted bytes in both directions, including IPv4/IPv6, DNS, UDP and TCP. Match flow tuple, time and direction to process observations, without recording payloads. Count bytes once at a stated layer; a successful send call, process throughput sample, or dropped packet is not a wire byte count. Where correlation, resolver attribution or blocked-attempt coverage fails, write **inconclusive**, not zero. Treat any unexplained request, including asset fetches, telemetry and updates, as a blocker until attributed, fixed and retested.

### Platform-specific observation

- **Windows:** With an existing [Sysmon](https://learn.microsoft.com/en-us/sysinternals/downloads/sysmon) installation, open Event Viewer → Applications and Services Logs → Microsoft → Windows → Sysmon → Operational. Filter the test window for events 1/5 (process creation/termination), 22 (DNS), 3 (network connections). Correlate ProcessGuid and parent, not just PID. Network events may be disabled; unsuccessful connection attempts and byte counts need additional evidence. Use the lab's existing connection-attempt trace and [Packet Monitor](https://learn.microsoft.com/en-us/windows-server/networking/technologies/pktmon/pktmon) at one adapter or an independent gateway for flow totals. Avoid summing copies from multiple layers.
- **macOS:** In [Activity Monitor](https://support.apple.com/guide/activity-monitor/view-information-about-processes-actmntr1001/mac), select View → All Processes, Hierarchically. Identify Seam and WebKit helpers, then check Network → Sent Bytes and Rcvd Bytes deltas. From before launch use Instruments' **Network Connections** instrument, not HTTP payload recording, and compare with a preconfigured [interface trace](https://developer.apple.com/documentation/network/recording-a-packet-trace). Samples can miss fast exits. Shared WebKit services, resolver delegation, denied attempts and incomplete interface coverage require independent process-aware observation; otherwise inconclusive.
- **Linux (repeat for X11 and Wayland):** From a disposable test account, start the *installed executable* under [strace](https://man7.org/linux/man-pages/man1/strace.1.html), e.g. `strace -f -tt -s 0 -e trace=socket,connect,sendto,sendmsg,sendmmsg -e raw=sendto,sendmsg,sendmmsg -- /path/to/seam`. Note PIDs, socket families and failed attempts; raw send arguments suppress payload decoding. On systemd-resolved hosts, compare [resolvectl monitor](https://www.freedesktop.org/software/systemd/man/latest/resolvectl.html) in a separate terminal with the lab observer. It shows local questions, not necessarily the calling PID or network packets. Existing resolver/webview services, inherited sockets, ordinary writes, asynchronous I/O and sandbox changes under tracing are blind spots. Repeat uninstrumented with the passive monitor active. Do not use traced runs for performance.

Record only synthetic, attributed totals. Never publish raw event logs, process command lines, addresses, hostnames, unrelated traffic or packet captures.

| OS, build hash | Tool/version, UTC window | Scope/control | Network condition | DNS / attempts / connections | Out + in bytes, layer | Loopback / IPC | Findings, blind spots |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Pending | — | — | Available | — | — | — | Not observed |
| Pending | — | — | Externally blocked | — | — | — | Not observed |

### Retention and approval checks

Use a fresh **synthetic** marker for each trial: `SEAM` followed by 16–32 uppercase ASCII letters or digits. Keep source files outside the app state. Confirm the marker really reaches the preview (e.g. visible table cell) or type a different one into an editable draft. Do not use private text. Set a distinct clipboard sentinel and note the contents and hashes of disposable export targets. Turn off clipboard history, cross-device clipboard, backup and sync for the test session.

Inspect app-owned logs, application data, webview profile/cache, temporary files and crash records **before the test, after dismissal, after quit and after restart**. Track process file writes independently to discover transient and alternate locations. Keep snapshots separate, static and local; never scan a live home directory, system temp directory, external source file or the intentionally exported file. Copy only the relevant disposable app-owned evidence into a dedicated directory named `seam-retention-snapshot` for each check, not a link or mount. Verify the checker with an intentionally marked file in a **separate control** snapshot first.

~~~sh
python3 -B scripts/evidence.py scan /path/to/seam-retention-snapshot
~~~

Type the exact test marker at the prompt, not on the command line. Only aggregate counts are emitted. Check names and UTF-8/16 file bytes, including across read boundaries. A hit, skipped link, unreadable item, or empty snapshot is unresolved. Roots must be trusted, stationary and isolated; never use an untrusted or changing tree. A clean literal scan **cannot** rule out images, compressed, transformed or encrypted data, erased temp files, swap, OS snapshots, memory dumps, system logs or unobserved caches. Inspect file changes and formats independently. Discard the disposable test environment according to lab policy.

Before any approval and after cancel, Escape, stale request, changed destination/content, replacement and restart, confirm the clipboard and target bytes are unchanged and no extra file exists. Attempt an existing-file save; it must not silently replace data. After a fresh approval, check only the chosen output changed once. Explicit exports persist; clipboard content can be read, retained or synced by the OS and other programs. Keep those intentional effects separate from app retention.

| OS / artifact | Checkpoint | State coverage / positive control | Hits / unchecked | Clipboard / targets | Gaps & verdict |
| --- | --- | --- | --- | --- | --- |
| Pending | — | — | — | — | Not observed |
