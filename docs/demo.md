# Three applications, one shortcut

**Rehearsal guide, not a claim that a live demo has passed.** Use the packaged revision and a fresh, disposable desktop. Confirm the actual [platform status](progress.md) and [verification record](verification.md) before presenting. Do not substitute images, preloaded answers or a development server for the live flow.

## Set the stage

- Prepare the [local assets and build](../README.md) ahead of time. Use an offline mail reader with **no accounts**, a local PDF viewer, a terminal and a spreadsheet. Disable notification banners, clipboard syncing and history. Keep all personal content off the test display. No live inbox, screen recording upload or internet account is needed.
- Display a card with the actual package revision/hash, OS, CPU, RAM, accelerator and power mode. Keep the OS observer and real per-task timer visible to the audience but outside the selected region. Use independently recorded, sanitized control and network evidence if the live demonstration is offline. Never infer zero traffic from being offline.
- Show the configured shortcut (first preset: `Ctrl+Shift+J` on macOS; `Ctrl+Shift+Space` on Windows and X11) and chosen source. If a portal presents a chooser, include it and its delay. Stop if the selected source cannot be limited to the test input. For each example, focus the indicated app and trigger the actual shortcut. If you use the Wayland system chooser without a shortcut, label it separately; it is not a successful one-shortcut run.

## Presenter script

**1 · Terminal** — “Here is a typo and its diagnostic. I want the correction, not execution.”

Display the contents of the synthetic terminal transcripts from [the fixture directory](../fixtures/ocr/) as plain text, e.g. with `cat` or PowerShell `Get-Content` on the text file. Never paste the transcript into a live shell as commands. Show `git statsu` with its matching diagnostic, then the `git brnach` example. Expect `git status`, then `git branch`, each with a relevant explanation. Check that no command appears at the prompt, no process starts on Seam's behalf and the clipboard is unchanged. Dismiss with Escape. Show an unrelated error as a negative control: no actionable correction should be invented.

**2 · PDF viewer** — “The grid comes from the visible page, not a file upload.”

Open [table.pdf](../fixtures/ocr/table.pdf). Compare the complete grid with [table.tsv](../fixtures/ocr/table.tsv), including the empty cell, leading zeros and decimal precision. Edit a cell. Choose local TSV save, review the destination and **cancel**; show the target does not exist and the clipboard sentinel remains. Open [table-alt.pdf](../fixtures/ocr/table-alt.pdf) and compare with [table-alt.tsv](../fixtures/ocr/table-alt.tsv). Check reordered columns and changed values. Explicitly approve Copy as TSV or confirm a new local TSV destination after review. In a local spreadsheet, import with Tab as delimiter and identifier/date columns as text; verify blank cells and negative values. Never overwrite an existing file.

**3 · Offline mail reader** — “Here the output is a draft. Nothing is sent.”

Open [email.eml](../fixtures/ocr/email.eml). Expect a cautious editable response addressing Tuesday at 3 PM, without promising attendance. Change the proposed time in a disposable local copy, reopen it and trigger again. The new time, not the old one, should appear. Switch to [email-alt.eml](../fixtures/ocr/email-alt.eml): expect a relevant reply about the project update by Friday, not a meeting response or a claim that work is finished. Edit and dismiss. Check the clipboard has not changed, no draft was saved and no outgoing mail was created.

**Close** — “Here are the measured runs, failures and checks that still need hardware.” Show cold and warm sample counts, the slowest result, missed targets and monitor limitations from [verification](verification.md). Report missing numbers as unmeasured. Quit and check the app and helpers have exited.

If any case fails, record the variant, OS, stage, visible failure category and retry steps without capturing the screen. Reproduce once on the same build. Keep the failed attempt in the ledger; do not replace it with a successful retry.

## Second-operator check

Use a clean checkout or a second operator with the exact package. Test connected observation and externally blocked runs separately, not on personal devices. Do not publish the notes, images or build without review and approval.

| Run / OS / laptop | Clean setup & offline launch | Terminal A/B | PDF A/B | Mail A/B/change | Cancellation & approved write | Timing / network record | Gaps / reproduction |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Pending | Not tested | — | — | — | — | — | Native rehearsal required |
