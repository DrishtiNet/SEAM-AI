// @vitest-environment jsdom
import {
	act,
	cleanup,
	fireEvent,
	render,
	screen,
	waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { PushToTalk } from "./PushToTalk";

const { invoke, events } = vi.hoisted(() => ({
	invoke: vi.fn(),
	events: new Map<string, (value: { payload: unknown }) => void>(),
}));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({
	listen: async (
		name: string,
		handler: (value: { payload: unknown }) => void,
	) => {
		events.set(name, handler);
		return () => events.delete(name);
	},
}));

function status(
	version: number,
	value: string,
	transcript?: string,
	transcript_press?: number,
) {
	act(() =>
		events.get("stt-status")?.({
			payload: {
				version,
				status: value,
				enabled: value !== "off",
				last_press: 0,
				transcript,
				transcript_press,
			},
		}),
	);
}
beforeEach(() => {
	invoke.mockReset().mockImplementation(async (command, args) => {
		if (command === "stt_status")
			return { status: "off", enabled: false, version: 0, last_press: 0 };
		if (command === "set_stt")
			return {
				status: "ready",
				enabled: args.enabled,
				version: 1,
				last_press: 0,
			};
		return undefined;
	});
});
afterEach(() => {
	cleanup();
	events.clear();
});

async function ready() {
	await waitFor(() =>
		expect(
			(
				screen.getByRole("button", {
					name: "Push-to-Talk",
				}) as HTMLButtonElement
			).disabled,
		).toBe(false),
	);
	fireEvent.click(screen.getByRole("button", { name: "Push-to-Talk" }));
	const hold = screen.getByRole("button", { name: "Hold to speak" });
	await waitFor(() => expect((hold as HTMLButtonElement).disabled).toBe(false));
	return hold;
}

function pointer(
	target: Window | HTMLElement,
	name: string,
	pointerId: number,
) {
	const event = new MouseEvent(name, { bubbles: true, button: 0 });
	Object.defineProperty(event, "pointerId", { value: pointerId });
	fireEvent(target, event);
}

describe("explicit push-to-talk", () => {
	it("does not press at launch or opt-in; keyboard release stops the matching hold", async () => {
		render(<PushToTalk expected={null} reviewEpoch="idle" />);
		const hold = await ready();
		expect(invoke.mock.calls.some(([name]) => name === "ptt_press")).toBe(
			false,
		);
		fireEvent.click(hold);
		expect(invoke.mock.calls.some(([name]) => name === "ptt_press")).toBe(
			false,
		);
		fireEvent.keyDown(hold, { key: " " });
		fireEvent.keyDown(hold, { key: " ", repeat: true });
		fireEvent.keyUp(window, { key: " " });
		expect(invoke.mock.calls.filter(([name]) => name === "ptt_press")).toEqual([
			["ptt_press", { id: 1, expected: null }],
		]);
		expect(invoke).toHaveBeenCalledWith("ptt_release", { id: 1 });
	});

	it("cancels on lost pointer capture, Escape and window blur", async () => {
		render(<PushToTalk expected={3} reviewEpoch="3:active" />);
		const hold = await ready();
		pointer(hold, "pointerdown", 7);
		pointer(hold, "lostpointercapture", 7);
		expect(invoke).toHaveBeenCalledWith("ptt_cancel", { id: 1 });
		pointer(hold, "pointerdown", 8);
		fireEvent.keyDown(window, { key: "Escape" });
		expect(invoke).toHaveBeenCalledWith("ptt_cancel", { id: 2 });
		pointer(hold, "pointerdown", 9);
		fireEvent.blur(window);
		expect(invoke).toHaveBeenCalledWith("ptt_cancel", { id: 3 });
	});

	it("cancels on pointer cancel, and a normal pointer release uses release", async () => {
		render(<PushToTalk expected={null} reviewEpoch="idle" />);
		const hold = await ready();
		pointer(hold, "pointerdown", 2);
		pointer(window, "pointercancel", 2);
		expect(invoke).toHaveBeenCalledWith("ptt_cancel", { id: 1 });
		pointer(hold, "pointerdown", 3);
		pointer(window, "pointerup", 3);
		expect(invoke).toHaveBeenCalledWith("ptt_release", { id: 2 });
	});

	it("keeps approval-like words as text and suppresses late text after dismissal", async () => {
		const v = render(<PushToTalk expected={5} reviewEpoch="5:active" />);
		const hold = await ready();
		fireEvent.keyDown(hold, { key: "Enter" });
		fireEvent.keyUp(window, { key: "Enter" });
		status(2, "transcript_ready", "approve execute confirm save send", 1);
		expect(screen.getByLabelText("Untrusted transcript").textContent).toBe(
			"approve execute confirm save send",
		);
		expect(
			invoke.mock.calls.some(([name]) =>
				["confirm", "execute", "save", "send"].includes(String(name)),
			),
		).toBe(false);
		v.rerender(<PushToTalk expected={null} reviewEpoch="5:idle" />);
		expect(screen.queryByLabelText("Untrusted transcript")).toBeNull();
		status(3, "transcript_ready", "approve", 1);
		expect(screen.queryByLabelText("Untrusted transcript")).toBeNull();
		v.unmount();
		expect(invoke).toHaveBeenCalledWith("ptt_cancel", { id: null });
	});
});
