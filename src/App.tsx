import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { PushToTalk } from "./PushToTalk";

type Config = {
	scope: string;
	shortcut: string;
	shortcuts: string[];
	portal: boolean;
	readiness: "loading" | "ready" | "failed";
	load_ms: number | null;
};
type Task =
	| { kind: "terminal"; command: string; explanation: string }
	| { kind: "reply"; draft: string }
	| { kind: "table"; cells: string[][]; warning: boolean }
	| { kind: "unknown"; reason: string };
type Review = { task: Task; evidence: string; score: number };
type Times = {
	capture: number;
	ocr: number;
	routing: number;
	action: number;
	render: number;
	total: number;
};
type VoiceStatus = {
	version: number;
	status: "off" | "starting" | "ready" | "unavailable";
};
const voiceLabels = {
	off: "Off",
	starting: "Starting",
	ready: "On",
	unavailable: "Unavailable",
};
type Phase = "idle" | "waiting" | "switch" | "review" | "error";
const problem = {
	denied:
		"Capture was denied. Check Screen Recording or your system’s sharing permissions, then retry.",
	unsupported:
		"This session cannot provide a supported capture. Check the platform requirements.",
	unavailable:
		"That window is not available. Focus a visible window other than Seam.",
	cancelled: "Capture cancelled. Nothing was copied or saved.",
	failed:
		"The window could not be read. Try again with a smaller, unobstructed window.",
	model:
		"The local reader failed. Check Tesseract 5 and the packaged English model.",
	timeout: "This preview expired. Capture again to start a fresh review.",
};
const labels = {
	reply: "Reply draft",
	terminal: "Git correction",
	table: "Table review",
	unknown: "No clear match",
};
const macCaptureProblem: Record<string, string> = {
	foreground: "Focus a visible window outside Seam, then try again.",
	visible_window:
		"The front window did not belong to the focused app. Close floating panels or menus and try a regular window.",
	window_changed:
		"The selected window changed during capture. Keep it focused until Seam responds.",
	list_timeout:
		"macOS took too long to list windows. Leave the same window focused and retry.",
	not_listed:
		"macOS did not list the selected window for capture. Try a regular, visible window.",
	size: "The selected window size is unsupported. Make the window smaller and retry.",
	frame_timeout:
		"macOS took too long to return the selected window’s image. Retry with the same window focused.",
	frame_missing:
		"macOS could not produce an image for this window. Try a regular, visible window.",
	frame_format:
		"The captured image size or format did not match. Let the window settle and try again.",
	frame_unreadable:
		"The window did not provide readable pixels. Try a different window.",
};
function captureProblem(reason: unknown) {
	if (typeof reason === "string" && Object.hasOwn(problem, reason)) {
		return problem[reason as keyof typeof problem];
	}
	if (reason && typeof reason === "object" && "mac_unavailable" in reason) {
		const stage = reason.mac_unavailable;
		if (typeof stage === "string" && Object.hasOwn(macCaptureProblem, stage)) {
			return `${macCaptureProblem[stage]} (mac-${stage.replaceAll("_", "-")})`;
		}
	}
	return problem.failed;
}
function Mark() {
	return (
		<svg
			width="24"
			height="24"
			viewBox="0 0 32 32"
			aria-hidden="true"
			fill="none"
			stroke="currentColor"
			strokeWidth="3.5"
			strokeLinecap="round"
		>
			<path d="M4 23V10q0-6 6-6h13M28 9v13q0 6-6 6H9" />
			<path d="m12 20 8-8" stroke="var(--accent)" />
		</svg>
	);
}
function Motif() {
	return (
		<svg aria-hidden="true" className="motif" viewBox="0 0 152 114" fill="none">
			<path
				d="M75 6h38q7 0 7 7v23M76 108H38q-7 0-7-7V78"
				stroke="currentColor"
				strokeWidth="2.4"
			/>
			<path
				d="M46 54h62M46 64h56M46 74h31"
				stroke="currentColor"
				strokeWidth="3"
			/>
			<path d="M46 36h32" stroke="var(--accent)" strokeWidth="7" />
			<path
				d="M8 98 144 16"
				stroke="var(--accent)"
				strokeWidth="2"
				strokeDasharray="6 5"
			/>
			<circle
				cx="114"
				cy="34"
				r="7"
				fill="var(--paper)"
				stroke="var(--accent)"
				strokeWidth="2"
			/>
		</svg>
	);
}
function Result({
	task,
	change,
	disabled,
}: {
	task: Task;
	change: (next: Task) => void;
	disabled: boolean;
}) {
	switch (task.kind) {
		case "unknown":
			return <p>{task.reason}</p>;
		case "terminal":
			return (
				<>
					<pre>{task.command}</pre>
					<p>{task.explanation} Seam never runs it.</p>
				</>
			);
		case "reply":
			return (
				<>
					<textarea
						spellCheck={false}
						autoComplete="off"
						autoCorrect="off"
						aria-label="Review reply"
						disabled={disabled}
						value={task.draft}
						maxLength={1500}
						onChange={(e) => change({ ...task, draft: e.currentTarget.value })}
					/>
					<p>Edit before copying. This draft won’t send a message.</p>
				</>
			);
		case "table":
			return (
				<>
					<div className="grid">
						<table>
							<caption>
								{task.cells.length} rows × {task.cells[0].length} columns
							</caption>
							<tbody>
								{task.cells.map((row, y) => (
									// biome-ignore lint/suspicious/noArrayIndexKey: Grid coordinates are invariant through edits.
									<tr key={y}>
										{row.map((v, x) => (
											// biome-ignore lint/suspicious/noArrayIndexKey: Grid coordinates are invariant through edits.
											<td key={x}>
												<input
													autoComplete="off"
													autoCorrect="off"
													spellCheck={false}
													value={v}
													disabled={disabled}
													aria-label={`Row ${y + 1}, column ${x + 1}`}
													maxLength={160}
													onChange={(e) => {
														const cells = task.cells.map((r) => r.slice());
														cells[y][x] = e.currentTarget.value;
														change({ ...task, cells });
													}}
												/>
											</td>
										))}
									</tr>
								))}
							</tbody>
						</table>
					</div>
					<p>
						{task.warning && <strong>Check gaps and edges. </strong>}Import as
						text to keep dates and leading zeros. Formula-like values are
						escaped; tabs and line breaks become spaces.
					</p>
				</>
			);
	}
}
export function App() {
	const [cfg, setCfg] = useState<Config>();
	const [phase, setPhase] = useState<Phase>("idle");
	const [review, setReview] = useState<Review>();
	const [notice, setNotice] = useState("");
	const [timing, setTiming] = useState<Times>();
	const [busy, setBusy] = useState(false);
	const [voice, setVoice] = useState<VoiceStatus>({
		version: 0,
		status: "off",
	});
	const [voiceBusy, setVoiceBusy] = useState(false);
	const [voiceError, setVoiceError] = useState(false);
	const receiveVoice = useCallback((next: VoiceStatus | undefined) => {
		if (next && Object.hasOwn(voiceLabels, next.status))
			setVoice((old) => (next.version >= old.version ? next : old));
	}, []);
	useEffect(() => {
		let active = true;
		const unlisten = listen<VoiceStatus>("voice-status", ({ payload }) => {
			if (active) receiveVoice(payload);
		});
		void unlisten
			.then(() => invoke<VoiceStatus>("voice_status"))
			.then((snapshot) => {
				if (active) receiveVoice(snapshot);
			})
			.catch(() => {
				if (active) setVoiceError(true);
			});
		return () => {
			active = false;
			void unlisten.then(
				(fn) => fn(),
				() => undefined,
			);
		};
	}, [receiveVoice]);
	async function toggleVoice() {
		setVoiceBusy(true);
		setVoiceError(false);
		try {
			receiveVoice(
				await invoke<VoiceStatus>("set_voice", {
					enabled: voice.status === "off",
				}),
			);
		} catch {
			setVoiceError(true);
		} finally {
			setVoiceBusy(false);
		}
	}
	const [dirty, setDirty] = useState(false);
	const [connecting, setConnecting] = useState(true);
	const current = useRef(0);
	const keyId = useId();
	const [requestId, setRequestId] = useState(0);
	const cleared = useRef(0);
	const revision = useRef(0);
	const heading = useRef<HTMLHeadingElement>(null);
	const inFlight = useRef(false);
	const reset = useCallback(() => {
		revision.current = 0;
		setTiming(undefined);
		setReview(undefined);
		setDirty(false);
		setNotice("");
		setBusy(false);
		inFlight.current = false;
	}, []);
	const dismiss = useCallback(() => {
		const id = current.current;
		cleared.current = id;
		reset();
		setPhase("idle");
		if (id) void invoke("dismiss", { id });
	}, [reset]);
	useEffect(() => {
		let active = true;
		const off = [
			listen<Config>("settings-updated", (e) => setCfg(e.payload)),
			listen<[number, boolean]>("waiting", ({ payload: [id, delayed] }) => {
				if (id <= current.current) return;
				current.current = id;
				setRequestId(id);
				reset();
				setPhase(delayed ? "switch" : "waiting");
			}),
			listen<[number, Review]>("review", ({ payload: [id, result] }) => {
				if (id !== current.current || id <= cleared.current) return;
				setReview(result);
				setPhase("review");
			}),
			listen<[number, unknown]>("fault", ({ payload: [id, reason] }) => {
				if (id !== current.current || id <= cleared.current) return;
				cleared.current = id;
				reset();
				setPhase("error");
				setNotice(captureProblem(reason));
			}),
		];
		Promise.all(off)
			.then(() => invoke<Config>("settings"))
			.then((value) => {
				if (active) {
					setCfg(value);
					setConnecting(false);
				}
			})
			.catch(() => {
				if (active) {
					setNotice("Desktop connection unavailable. Restart Seam.");
					setConnecting(false);
				}
			});
		const cancel = (e: KeyboardEvent) => {
			if (e.key === "Escape") {
				e.preventDefault();
				dismiss();
			}
		};
		const stop = (e: Event) => e.preventDefault();
		const blocked = ["contextmenu", "dragstart", "copy", "cut", "drop"];
		for (const name of blocked) window.addEventListener(name, stop);
		window.addEventListener("keydown", cancel);
		return () => {
			active = false;
			for (const item of off) void item.then((unsub) => unsub());
			window.removeEventListener("keydown", cancel);
			for (const name of blocked) window.removeEventListener(name, stop);
		};
	}, [dismiss, reset]);
	const kind = review?.task.kind;
	useEffect(() => {
		if (phase !== "review" || !kind || current.current !== requestId) return;
		const id = current.current;
		heading.current?.focus();
		let second = 0;
		const first = requestAnimationFrame(() => {
			second = requestAnimationFrame(() => {
				void invoke<Times | null>("presented", { id }).then((value) => {
					if (id === current.current && id > cleared.current && value)
						setTiming(value);
				});
			});
		});
		return () => {
			cancelAnimationFrame(first);
			cancelAnimationFrame(second);
		};
	}, [phase, kind, requestId]);
	function change(next: Task) {
		if (!review || busy || next.kind === "terminal" || next.kind === "unknown")
			return;
		setReview({ ...review, task: next });
		setNotice("");
		setDirty(true);
		const id = current.current,
			rev = ++revision.current;
		const edit =
			next.kind === "reply" ? next : { kind: "table", cells: next.cells };
		const valid = () =>
			current.current === id &&
			id > cleared.current &&
			revision.current === rev;
		void invoke("revise", { id, revision: rev, edit })
			.then(() => {
				if (valid()) setDirty(false);
			})
			.catch(() => {
				if (valid())
					setNotice(
						"Edit is too long or invalid. Shorten the result to continue.",
					);
			});
	}
	async function consent(save: boolean) {
		if (inFlight.current || busy || dirty || !timing) return;
		const id = current.current;
		inFlight.current = true;
		setBusy(true);
		setNotice("");
		const valid = () => current.current === id && id > cleared.current;
		try {
			const [wait, total] = await invoke<[number, number]>("confirm", {
				id,
				revision: revision.current,
				save,
			});
			if (valid())
				setNotice(
					(save ? "Saved" : "Copied") +
						" · Review " +
						wait +
						" ms · Total " +
						total +
						" ms",
				);
		} catch (e) {
			if (valid()) setNotice(typeof e === "string" ? e : "Action unavailable.");
		} finally {
			if (valid()) {
				setBusy(false);
				inFlight.current = false;
			}
		}
	}
	const waiting = phase === "waiting" || phase === "switch";
	const canWrite = !!kind && kind !== "unknown";
	return (
		<main>
			<header>
				<span className="brand">
					<Mark />
					Seam
				</span>
				<span className="status">
					{connecting || cfg?.readiness === "loading"
						? "Preparing reader"
						: cfg?.readiness === "ready"
							? "Local reader"
							: "Reader unavailable"}
				</span>
				<button
					className="link"
					type="button"
					onClick={() => void invoke("quit")}
				>
					Quit
				</button>
			</header>
			<section>
				<div className="eyebrow">
					{cfg?.scope ?? "On this device"}
					{timing && <span>{timing.total} ms</span>}
				</div>
				{review ? (
					<>
						<h1 ref={heading} tabIndex={-1}>
							{labels[review.task.kind]}
						</h1>
						<div className="meta">
							{review.evidence}
							{review.score > 0 && ` · Match score ${review.score}/100`}
						</div>
						<Result task={review.task} change={change} disabled={busy} />
						{canWrite && (
							<small>
								Confirm in the system dialog. Clipboard history or sync may
								retain copies.
							</small>
						)}
					</>
				) : (
					<>
						<div className="hero">
							<div>
								<h1>
									{phase === "error"
										? "Try another capture"
										: phase === "switch"
											? "Switch windows now"
											: waiting
												? "Reading…"
												: "One window at a time."}
								</h1>
								<p>
									{phase === "switch"
										? "Focus the target within three seconds."
										: waiting
											? "Reading the chosen source locally. In Seam, Esc cancels."
											: cfg?.portal
												? "Choose one source in the system picker."
												: "Focus a Git error, a PDF table or an email, then press the shortcut to review a suggestion."}
								</p>
							</div>
							{!waiting && <Motif />}
						</div>
						{!waiting && cfg && (
							<div className="keys">
								{cfg.portal ? (
									<span>{cfg.shortcut || "Use the system chooser."}</span>
								) : (
									<>
										<label htmlFor={keyId}>Shortcut</label>
										<select
											id={keyId}
											aria-describedby={`${keyId}-help`}
											value={cfg.shortcut}
											onChange={async (e) => {
												const key = e.currentTarget.value;
												try {
													await invoke("remap", { key });
													setCfg(await invoke<Config>("settings"));
													setNotice("");
												} catch {
													setNotice(
														"Shortcut unavailable. Try a different combination.",
													);
												}
											}}
										>
											{!cfg.shortcut && (
												<option value="">Choose a free shortcut</option>
											)}
											{cfg.shortcuts.map((k) => (
												<option key={k} value={k}>
													{k.split("+").join(" + ")}
												</option>
											))}
										</select>
										<small id={`${keyId}-help`}>
											If the shortcut opens another app, choose a different one
											or use Capture in 3s.
										</small>
									</>
								)}
							</div>
						)}
						{cfg?.readiness === "failed" && <p>{problem.model}</p>}
					</>
				)}
				{timing && (
					<details>
						<summary>Timing breakdown</summary>
						<small>
							Capture {timing.capture} · OCR {timing.ocr} · Routing{" "}
							{timing.routing} · Action {timing.action} · Render {timing.render}{" "}
							ms. Reader setup {cfg?.load_ms} ms separately.
						</small>
					</details>
				)}
				<output className="notice">{notice}</output>
				<div className="voice-feedback">
					<button
						type="button"
						className="link"
						aria-pressed={voice.status !== "off"}
						disabled={voiceBusy}
						onClick={() => void toggleVoice()}
					>
						Voice feedback
					</button>
					<output>
						{voiceError
							? "Voice control unavailable"
							: voiceLabels[voice.status]}
					</output>
				</div>
				<PushToTalk
					expected={phase === "idle" || phase === "error" ? null : requestId}
					reviewEpoch={`${requestId}:${phase === "idle" || phase === "error" ? phase : "active"}`}
				/>
			</section>
			<footer>
				{phase === "idle" ? (
					<small>Review only until you approve.</small>
				) : (
					<button type="button" className="link" onClick={dismiss}>
						{waiting ? "Cancel" : "Dismiss"} <kbd>Esc</kbd>
					</button>
				)}
				{!waiting &&
					(canWrite ? (
						<div className="actions">
							{kind === "table" && (
								<button
									type="button"
									disabled={busy || dirty || !timing}
									onClick={() => consent(true)}
								>
									Save TSV…
								</button>
							)}
							<button
								className="primary"
								type="button"
								disabled={busy || dirty || !timing}
								onClick={() => consent(false)}
							>
								{kind === "table" ? "Copy TSV…" : "Copy…"}
							</button>
						</div>
					) : (
						<button
							className="primary"
							type="button"
							disabled={cfg?.readiness !== "ready"}
							onClick={() => void invoke("manual")}
						>
							{cfg?.portal ? "Choose source…" : "Capture in 3s"}
						</button>
					))}
			</footer>
		</main>
	);
}
