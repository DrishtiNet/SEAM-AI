# PS4 Feature Architecture, Tech Stack & Standout Blueprint

**Problem Statement:** PS4 — A Private AI Helper That Sees Your Screen  
**Core Targets:** Under 1.5 seconds end-to-end on a normal laptop | 100% on-device (zero network traffic) | Human-in-the-loop approval before every action | At least 3–5 real tasks across different apps

---

## 1. Recommended Tech Stack & Why Each Tool Wins

Every tool below is selected specifically for **Windows laptops**, **100% offline execution**, and **sub-1.5-second speed** without requiring a high-end GPU.

| Layer | Best Tool / Software Choice | Why It Beats Alternatives |
| :--- | :--- | :--- |
| **Desktop Shell & Floating UI** | **PySide6 (Qt6)** or **Tauri + React** | Native always-on-top translucent Spotlight-style popup, smooth animations, system tray support, and crisp table previews without opening a browser window. |
| **Global Shortcut & Window Detection** | **Pynput / Keyboard** + **Windows Win32 API** | Instant (< 15 ms) hotkey trigger, active window title/process detection, and window-handle pinning so actions never fire into the wrong app. |
| **Fast Screen Capture** | **MSS (Multiple Screen Shots)** in RAM | Captures the exact active window rectangle in ~20 ms directly into memory with dual-monitor and fractional DPI (125%/150%) awareness. |
| **Primary Context Extraction** | **Windows UI Automation** | Extracts live text directly from terminals, browsers, chat apps, and forms in under 30 ms—skipping heavy image processing whenever possible. |
| **Fallback Local OCR (Scanned PDFs/Images)** | **RapidOCR (ONNX CPU)** or **Windows WinRT OCR** | Runs purely on laptop CPU in 120–250 ms with exact bounding-box coordinates for geometric table reconstruction—far faster than Tesseract or heavy VLMs. |
| **Role & Semantic Intent Router** | **EmbeddingGemma 2** (local quantized) + App Heuristics | Maps unseen apps and non-standard Indian form labels (such as "Applicant Full Name" or "PIN Code") offline in under 30 ms without hardcoding rules. |
| **Local Reasoning Engine** | **Ollama** or **llama.cpp** running **Gemma 4 E2B (4-bit QAT)** or **Qwen2.5-1.5B (Q4)** | Kept warm in RAM at all times; generates structured action plans in 400–750 ms on a normal laptop with zero cloud calls. |
| **Spreadsheet & Schedule Export** | **OpenPyXL** (Excel) + **iCalendar (ICS)** + **SQLite** | Produces clean Excel/CSV exports, local daily notes, and standard calendar invite files completely offline with zero cloud APIs. |
| **Offline Voice Feedback (Optional)** | **Windows SAPI5 (pyttsx3)** or **Piper TTS (ONNX)** | Speaks concise 1-line action summaries asynchronously after the popup appears, adding 0 ms to the primary 1.5-second latency budget. |
| **Offline Push-to-Talk Voice (Optional)** | **Vosk (Small Indian English Model)** + **SoundDevice** | Recognizes short hands-free commands ("Approve", "Copy", "Cancel", "Export Excel") in under 150 ms on CPU with RAM-only audio. |
| **Privacy & Network Verification** | **Psutil** + **Windows Firewall / Airplane Mode** | Live per-process byte and socket counter proving 0 bytes sent externally during the entire session. |

---

## 2. Core User-Friendly Features (Must-Have Foundation)

### Feature 1: Spotlight-Style Floating Command Card
- **What It Does:** Pressing a single shortcut opens a clean, translucent floating card directly over the active window—no switching tabs or opening a terminal.
- **User Experience:** Fully keyboard-first: **Enter** to approve and execute, **E** to tweak the suggested reply or command inline, **C** to copy only, and **Esc** to cancel and wipe memory.
- **Integration:** Sits as the single unified approval gate for every task and role so the user learns one consistent interaction model.

### Feature 2: Quiet System Tray Companion & 1-Click Role Switcher
- **What It Does:** Runs silently in the Windows System Tray with a live readiness indicator (**Green** = Local model warm and offline-ready, **Amber** = Loading).
- **User Experience:** Automatically detects the user's current role (**Developer**, **Analyst**, **Professional**, **Operator**, **Daily Planner**), with a 1-click pill on the popup card if the user wants to switch roles manually.
- **Integration:** Also houses the **Local Profile Editor** (for smart form-filling), **Voice Toggle**, **Today's Local Agenda Drawer**, and **Jury Benchmark Launcher**.

### Feature 3: Five High-Value Cross-App Roles & Tasks
1. **Developer (Terminal & IDE Error Fixer):** Reads tracebacks and CLI errors from PowerShell, CMD, Windows Terminal, or VS Code; filters noisy multi-line stack traces to the root cause; proposes a 1-line fix command; runs only after explicit approval.
2. **Analyst (PDF & Browser Table to Excel/CSV):** Extracts tables from both native PDFs and scanned/image-only PDFs; renders a clean **mini visual table preview** inside the floating card; saves to Excel/CSV or copies formatted rows for spreadsheets after approval.
3. **Professional (Context-Aware Email & Chat Reply Drafter):** Reads incoming threads in Gmail, Outlook, Slack, Teams, or WhatsApp Web—including informal **Hinglish** and emojis—and drafts a crisp, tone-matched reply ready to edit, copy, or paste.
4. **Operator (Smart Local Form Autofill):** Detects visible form fields on websites (including non-standard Indian labels like "Mobile (+91)" and "PIN Code"), maps them against the user's local profile, previews every field-value pair, and fills only after approval.
5. **Daily Planner (100% Offline Meetup Scheduler & Daily Notes):** Extracts meeting dates, times, and action items from chats or emails; saves them into a local agenda and Markdown daily note vault; generates a standard calendar invite file (ICS) that opens natively in Windows Calendar/Outlook without touching any cloud API.

---

## 3. Standout Innovations (How You Beat Every Other Team)

### Innovation 1: 3-Tier Cascading Screen Perception (Sub-1.5s Without Heavy GPUs)
- **How It Works:** Instead of sending every full-screen image to a slow vision model, the app exits at the fastest layer: **Tier 0** reads native Windows UI Automation text (~25 ms); **Tier 1** triggers cropped local OCR only when UI text is empty (~150 ms); **Tier 2** sends only a compressed, high-signal text slice to the warm local model (~550 ms).
- **Why It Stands Out:** Delivers 5x–10x lower latency than typical local vision wrappers and keeps total response time reliably under 1.2 seconds even under background laptop load.

### Innovation 2: Local "Screen Airlock" (Privacy & Prompt-Injection Firewall)
- **RAM-Only Pixel Buffer:** Screenshots stay strictly in volatile memory and are wiped immediately when the card closes—leaving zero temporary image files on disk.
- **Pre-Inference Secret Redaction:** Automatically detects and masks visible API keys, passwords, tokens, and sensitive IDs before the local model or UI logs ever see them, displaying a visible badge (*"2 secrets masked"*).
- **On-Screen Prompt-Injection & Destructive Command Shield:** Treats all screen content as untrusted data and runs an independent safety filter that turns the card border **crimson red** and blocks 1-click execution on dangerous commands (recursive deletes, database drops, remote script downloads, or hidden prompt injections).

### Innovation 3: Deterministic Geometric Table Reconstruction
- **How It Works:** Rather than asking a small local language model to transcribe financial numbers (which causes hallucinated digits and shifted columns on Indian currency commas), the app reconstructs table rows and columns mathematically from OCR bounding-box coordinates and uses the local model only for clean column headers.
- **Why It Stands Out:** Guarantees 100% numeric accuracy on messy invoices, GST bills, and financial reports.

### Innovation 4: Window-Handle Pinning (Zero Wrong-Window Execution)
- **How It Works:** Locks every proposed action to the exact operating-system window handle captured when the shortcut was pressed. If the user clicks into another app while reviewing the popup, the helper either restores the exact original window or safely copies to clipboard with a warning.
- **Why It Stands Out:** Eliminates one of the biggest real-world failure modes of desktop AI assistants.

### Innovation 5: Live X-Ray Latency Strip & Fortress Privacy Badge
- **How It Works:** Every floating card displays a clean bottom telemetry bar showing exact stage-by-stage timing (**Capture · Extract · Local AI · Total**, glowing green under 1.5s) alongside a live **0 B Outbound | Offline Verified** shield badge and clickable Privacy Inspector.
- **Why It Stands Out:** Gives judges instant, visual proof of both the 1.5-second speed limit and zero-network privacy on every single demo action.

---

## 4. Optional Offline Voice Integration (Seamless, Zero Latency Penalty)

Voice is integrated strictly as an **optional, toggleable accessibility layer** so it enhances usability without ever risking the 1.5-second benchmark or offline compliance:

1. **Async Offline Voice Feedback (TTS):** Powered by Windows SAPI5 (or local Piper TTS) in a dedicated background thread. It fires *only after* the floating card has already rendered and the latency timer has stopped—so it adds **0 ms** to measured speed. Pressing **Esc** immediately mutes it.
2. **Optional Push-to-Talk Voice Commands (Separate Hotkey):** Powered by the tiny offline **Vosk Indian English** model with RAM-only microphone capture (zero audio files saved to disk). Supports short hands-free commands (*"Approve"*, *"Copy"*, *"Cancel"*, *"Export Excel"*).
3. **Strict Voice Guardrails:**
   - Never uses cloud speech APIs (stays 100% Airplane-Mode safe).
   - Never blocks or slows down the primary screen-capture shortcut.
   - Voice **"Approve"** is strictly disabled whenever the Screen Airlock flags a dangerous command or prompt injection.
   - Degrades gracefully with zero crashes if no microphone is connected.

---

## 5. End-to-End Integration Architecture (How Everything Connects)

1. **Startup (Warm & Offline):** App launches into the System Tray, locks offline environment flags, warms up the local model in RAM, and starts the per-process zero-network monitor.
2. **Trigger & Capture:** User presses the primary shortcut → active window handle, process name, and RAM-only screenshot are captured with DPI awareness.
3. **Perception & Airlock:** Cascading extractor pulls native UI text (or falls back to local OCR) → Screen Airlock masks secrets and checks for prompt injections.
4. **Routing & Local Inference:** Role router selects the exact task handler → warm local model produces a concise structured action (while tables use deterministic bounding-box geometry).
5. **HITL Review & Telemetry:** Floating card renders with the action preview, live millisecond latency strip, and zero-network badge; optional offline TTS speaks a 1-line summary in the background.
6. **Safe Execution & Cleanup:** On user approval (keyboard, click, or optional push-to-talk), the action executes safely against the pinned window or writes atomically to disk, shows a confirmation toast, and wipes all screenshot memory.

---

## 6. Prioritized Implementation TODO Roadmap

### Phase 1: Core Sub-1.5s Engine (Highest Priority)
- [ ] Set up the System Tray shell, global shortcut listener, DPI-aware active-window capture (RAM-only), and window-handle pinning.
- [ ] Implement the 3-tier perception cascade (Windows UI Automation first, RapidOCR/WinRT OCR fallback).
- [ ] Connect the warm local model (Gemma 4 E2B or Qwen2.5-1.5B via Ollama/llama.cpp) and lock total latency under 1.2 seconds.

### Phase 2: Five Role-Specific Tasks & HITL Overlay
- [ ] Build the Spotlight-style floating approval card with keyboard-first controls (Enter / Edit / Copy / Esc).
- [ ] Implement Developer terminal error fixing with multi-line traceback noise filtering.
- [ ] Implement Analyst PDF/browser table extraction with geometric row/column reconstruction, mini table preview, and safe Excel/CSV export.
- [ ] Implement Professional email/chat reply drafting with Hinglish and emoji support.
- [ ] Implement Operator smart form autofill with a Tray-based Local Profile Editor and semantic label matching.
- [ ] Implement Daily Planner offline meetup scheduling (local SQLite agenda + ICS export) and local Markdown daily notes.

### Phase 3: Standout Privacy, Security & Telemetry Layer
- [ ] Build the Screen Airlock: pre-inference secret redaction, on-screen prompt-injection blocking, and destructive-command crimson shield.
- [ ] Add the Live X-Ray Latency Strip and live **0 B Outbound | Offline Verified** Privacy Inspector inside the floating card.
- [ ] Build the 1-click **Jury Benchmark & Hardware Report** generator (CPU, RAM, GPU, per-task timings, and offline proof).

### Phase 4: Optional Offline Voice Polish (Build Last)
- [ ] Add async Windows SAPI5 voice feedback (TTS) with a System Tray ON/OFF toggle and instant mute on Esc.
- [ ] Add optional Push-to-Talk offline voice commands using the Vosk Indian English model (RAM-only audio, dangerous-command voice lock, graceful no-mic fallback).

### Phase 5: Pre-Submission Verification (Before 2:00 PM Cutoff)
- [ ] Run all 5 tasks in **Airplane Mode** and verify 0 bytes outbound, 0 DNS queries, and 0 temporary screenshots on disk.
- [ ] Verify end-to-end latency stays under 1.5 seconds even under heavy background CPU load and dual-monitor DPI scaling.
- [ ] Perform a clean GitHub clone on a fresh folder to confirm 1–3 step offline setup with zero hardcoded paths or committed secrets.
