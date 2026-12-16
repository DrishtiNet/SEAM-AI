import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useId, useRef, useState } from "react";

const labels = {
	off: "Off",
	preparing: "Preparing local recognizer",
	ready: "Hold to speak",
	opening: "Opening microphone",
	listening: "Listening (Offline)",
	processing: "Processing locally",
	transcript_ready: "Transcript ready",
	unavailable: "Local speech recognition unavailable",
	model_unavailable: "Local recognizer or model unavailable",
	microphone_unavailable: "Microphone unavailable",
	permission_required: "Allow microphone access, then hold again",
	permission_denied: "Microphone permission denied",
	unsupported_audio: "Microphone format unsupported",
	invalid_audio: "Too little or invalid audio",
	playback_busy: "Could not verify speech output stopped",
	recognition_failed: "No usable transcript",
	cancelled: "Cancelled",
};

type Snapshot = {
	version: number;
	enabled: boolean;
	status: keyof typeof labels;
	last_press: number;
	transcript?: string | null;
	transcript_press?: number | null;
};
type Gesture = { id: number; kind: "pointer" | "key"; input: number | string };

const retryable = new Set<Snapshot["status"]>([
	"ready",
	"transcript_ready",
	"microphone_unavailable",
	"permission_required",
	"permission_denied",
	"unsupported_audio",
	"invalid_audio",
	"playback_busy",
	"recognition_failed",
	"cancelled",
]);

export function PushToTalk({
	reviewEpoch,
	expected,
}: {
	reviewEpoch: string;
	expected: number | null;
}) {
	const statusId = useId();
	const [current, setCurrent] = useState<Snapshot>();
	const [changing, setChanging] = useState(false);
	const [held, setHeld] = useState(false);
	const [failed, setFailed] = useState(false);
	const gesture = useRef<Gesture | null>(null);
	const serial = useRef(0);
	const wantedTranscript = useRef<number | null>(null);
	const newest = useRef(-1);
	const mounted = useRef(false);

	const receive = useCallback((value: Snapshot | undefined) => {
		if (
			!mounted.current ||
			!value ||
			!Object.hasOwn(labels, value.status) ||
			value.version < newest.current
		)
			return;
		newest.current = value.version;
		serial.current = Math.max(serial.current, value.last_press);
		setCurrent(
			wantedTranscript.current !== null &&
				value.transcript_press === wantedTranscript.current
				? value
				: { ...value, transcript: null },
		);
	}, []);

	const send = useCallback(
		(command: string, args?: Record<string, number | boolean | null>) => {
			void invoke<Snapshot>(command, args).then(receive, () => {
				if (mounted.current) setFailed(true);
			});
		},
		[receive],
	);

	const stop = useCallback(
		(cancel: boolean, kind?: Gesture["kind"], input?: Gesture["input"]) => {
			const active = gesture.current;
			if (kind && (active?.kind !== kind || active.input !== input)) return;
			if (!active && !cancel) return;
			gesture.current = null;
			if (mounted.current) setHeld(false);
			if (cancel) {
				wantedTranscript.current = null;
				if (mounted.current) {
					setCurrent((old) =>
						old?.transcript ? { ...old, transcript: null } : old,
					);
				}
			}
			send(cancel ? "ptt_cancel" : "ptt_release", { id: active?.id ?? null });
		},
		[send],
	);

	useEffect(() => {
		mounted.current = true;
		const listener = listen<Snapshot>("stt-status", ({ payload }) =>
			receive(payload),
		);
		void listener
			.then(() => invoke<Snapshot>("stt_status"))
			.then(receive, () => {
				if (mounted.current) setFailed(true);
			});
		const blur = () => stop(true);
		const up = (event: PointerEvent) => stop(false, "pointer", event.pointerId);
		const cancel = (event: PointerEvent) =>
			stop(true, "pointer", event.pointerId);
		const keyUp = (event: KeyboardEvent) => stop(false, "key", event.key);
		const keyDown = (event: KeyboardEvent) => {
			if (event.key === "Escape") stop(true);
		};
		window.addEventListener("blur", blur);
		window.addEventListener("pointerup", up);
		window.addEventListener("pointercancel", cancel);
		window.addEventListener("keyup", keyUp);
		window.addEventListener("keydown", keyDown);
		return () => {
			mounted.current = false;
			stop(true);
			void listener.then(
				(unlisten) => unlisten(),
				() => undefined,
			);
			window.removeEventListener("blur", blur);
			window.removeEventListener("pointerup", up);
			window.removeEventListener("pointercancel", cancel);
			window.removeEventListener("keyup", keyUp);
			window.removeEventListener("keydown", keyDown);
		};
	}, [receive, stop]);

	const priorReview = useRef(reviewEpoch);
	useEffect(() => {
		if (priorReview.current !== reviewEpoch) stop(true);
		priorReview.current = reviewEpoch;
	}, [reviewEpoch, stop]);

	const ready = !!current?.enabled && retryable.has(current.status);
	function start(kind: Gesture["kind"], input: Gesture["input"]) {
		if (!ready || gesture.current || serial.current >= 0xffffffff) return false;
		const id = ++serial.current;
		gesture.current = { id, kind, input };
		setHeld(true);
		setFailed(false);
		wantedTranscript.current = id;
		setCurrent((old) => (old ? { ...old, transcript: null } : old));
		send("ptt_press", { id, expected });
		return true;
	}
	async function toggle() {
		setChanging(true);
		setFailed(false);
		if (current?.enabled) stop(true);
		try {
			receive(
				await invoke<Snapshot>("set_stt", { enabled: !current?.enabled }),
			);
		} catch {
			setFailed(true);
		} finally {
			setChanging(false);
		}
	}

	return (
		<div className="push-to-talk">
			<div className="voice-feedback">
				<button
					type="button"
					className="link"
					aria-pressed={current?.enabled ?? false}
					disabled={changing || !current}
					onClick={() => void toggle()}
				>
					Push-to-Talk
				</button>
				<button
					type="button"
					disabled={!ready && !held}
					aria-describedby={statusId}
					onPointerDown={(event) => {
						if (event.button !== 0 || !start("pointer", event.pointerId))
							return;
						try {
							event.currentTarget.setPointerCapture(event.pointerId);
						} catch {
							/* Window-level release remains active. */
						}
					}}
					onLostPointerCapture={(event) =>
						stop(true, "pointer", event.pointerId)
					}
					onKeyDown={(event) => {
						if (event.key !== " " && event.key !== "Enter") return;
						event.preventDefault();
						if (!event.repeat) start("key", event.key);
					}}
					onBlur={() => {
						if (gesture.current?.kind === "key") stop(true);
					}}
				>
					Hold to speak
				</button>
				<output id={statusId}>
					{failed
						? "Local voice control unavailable"
						: labels[current?.status ?? "off"]}
				</output>
			</div>
			{current?.transcript && (
				<div>
					<small>Transcript only. Nothing is approved or run by voice.</small>
					<figure aria-label="Untrusted transcript">
						<pre>{current.transcript}</pre>
					</figure>
				</div>
			)}
		</div>
	);
}
