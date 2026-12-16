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
import { App } from "./App";

const { calls, events } = vi.hoisted(() => ({
	calls: vi.fn(),
	events: new Map<string, (event: { payload: unknown }) => void>(),
}));
vi.mock("@tauri-apps/api/core", () => ({ invoke: calls }));
vi.mock("@tauri-apps/api/event", () => ({
	listen: async (
		name: string,
		receive: (event: { payload: unknown }) => void,
	) => {
		events.set(name, receive);
		return () => events.delete(name);
	},
}));
const config = {
	shortcut: "Ctrl+Shift+J",
	shortcuts: ["Ctrl+Shift+J", "Ctrl+Shift+K", "Ctrl+Shift+L"],
	scope: "Focused window",
	portal: false,
	readiness: "ready",
	load_ms: 60,
};
const send = (name: string, payload: unknown) =>
	events.get(name)?.({ payload });
const terminal = {
	kind: "terminal",
	command: "git status",
	explanation: "Review before copying.",
};
function result(id: number, task: unknown) {
	act(() => {
		send("waiting", [id, false]);
		send("review", [id, { task, score: 92, evidence: "Test evidence" }]);
	});
}
beforeEach(async () => {
	calls.mockReset().mockImplementation(async (name) => {
		switch (name) {
			case "settings":
				return config;
			case "voice_status":
				return { version: 0, status: "off" };
			case "set_voice":
				return { version: 1, status: "starting" };
			case "presented":
				return {
					capture: 10,
					ocr: 51,
					routing: 3,
					action: 2,
					render: 18,
					total: 84,
				};
			case "confirm":
				return [250, 350];
			default:
				return undefined;
		}
	});
	render(<App />);
	await screen.findByText("Local reader");
});
afterEach(() => {
	cleanup();
	events.clear();
});
describe("Review panel", () => {
	it("shows configured shortcut presets and keeps manual capture available", () => {
		const shortcut = screen.getByRole("combobox", {
			name: "Shortcut",
		}) as HTMLSelectElement;
		expect(shortcut.value).toBe("Ctrl+Shift+J");
		expect(Array.from(shortcut.options, (option) => option.value)).toEqual(
			config.shortcuts,
		);
		fireEvent.click(screen.getByRole("button", { name: "Capture in 3s" }));
		expect(calls).toHaveBeenCalledWith("manual");
	});

	it("renders only known macOS capture stages and keeps existing generic faults", () => {
		act(() => {
			send("waiting", [1, false]);
			send("fault", [1, { mac_unavailable: "window_changed" }]);
		});
		expect(screen.getByText(/mac-window-changed/)).toBeTruthy();
		expect(screen.queryByRole("button", { name: "Copy…" })).toBeNull();
		act(() => {
			send("waiting", [2, true]);
			send("fault", [2, { mac_unavailable: "<untrusted window title>" }]);
		});
		expect(screen.getByText(/The window could not be read/)).toBeTruthy();
		expect(screen.queryByText(/untrusted window title/)).toBeNull();
		act(() => {
			send("waiting", [3, false]);
			send("fault", [3, "unavailable"]);
		});
		expect(screen.getByText(/That window is not available/)).toBeTruthy();
	});

	it("requires deliberate action after render, not the trigger key", async () => {
		result(1, terminal);
		const button = screen.getByRole("button", {
			name: "Copy…",
		}) as HTMLButtonElement;
		expect(button.disabled).toBe(true);
		fireEvent.keyDown(window, { key: " " });
		await waitFor(() => expect(button.disabled).toBe(false));
		expect(calls.mock.calls.some(([name]) => name === "confirm")).toBe(false);
		fireEvent.click(button);
		await screen.findByText(/Copied/);
		expect(calls).toHaveBeenCalledWith("confirm", {
			id: 1,
			revision: 0,
			save: false,
		});
	});
	it("measures same-kind replacement, ignores stale output and clears on Escape", async () => {
		result(4, terminal);
		await screen.findByText("84 ms");
		result(5, { ...terminal, command: "git branch" });
		await waitFor(() =>
			expect(calls).toHaveBeenCalledWith("presented", { id: 5 }),
		);
		act(() => send("review", [4, { task: terminal }]));
		expect(screen.getByText("git branch")).toBeTruthy();
		fireEvent.keyDown(window, { key: "Escape" });
		expect(screen.queryByText("git branch")).toBeNull();
		expect(calls).toHaveBeenCalledWith("dismiss", { id: 5 });
		act(() => send("review", [5, { task: terminal }]));
		expect(screen.queryByText("git status")).toBeNull();
	});
	it("treats markup as text and asks only for the edited reply", async () => {
		result(8, { kind: "reply", draft: "<img src=x onerror=alert(1)>" });
		expect(document.querySelector("img")).toBeNull();
		fireEvent.change(screen.getByRole("textbox"), {
			target: { value: "Thank you" },
		});
		await screen.findByText("84 ms");
		fireEvent.click(screen.getByText("Copy…"));
		await screen.findByText(/Copied/);
		expect(calls).toHaveBeenCalledWith("confirm", {
			id: 8,
			revision: 1,
			save: false,
		});
	});
	it("updates a blank cell before requesting a destination", async () => {
		result(2, {
			kind: "table",
			cells: [
				["Item", "Count"],
				["Pens", ""],
			],
			warning: true,
		});
		fireEvent.change(screen.getByLabelText("Row 2, column 2"), {
			target: { value: "31" },
		});
		await screen.findByText("84 ms");
		fireEvent.click(screen.getByText("Save TSV…"));
		await screen.findByText(/Saved/);
		expect(calls).toHaveBeenCalledWith("confirm", {
			id: 2,
			revision: 1,
			save: true,
		});
	});
	it("requires explicit voice opt-in and sends no synthesis text", async () => {
		const button = screen.getByRole("button", { name: "Voice feedback" });
		expect(button.getAttribute("aria-pressed")).toBe("false");
		expect(calls.mock.calls.some(([name]) => name === "set_voice")).toBe(false);
		fireEvent.click(button);
		await screen.findByText("Starting");
		expect(calls).toHaveBeenCalledWith("set_voice", { enabled: true });
		act(() => send("voice-status", { version: 2, status: "ready" }));
		expect(screen.getByText("On")).toBeTruthy();
		fireEvent.click(button);
		expect(calls).toHaveBeenCalledWith("set_voice", { enabled: false });
		act(() => send("voice-status", { version: 3, status: "off" }));
		act(() => send("voice-status", { version: 2, status: "ready" }));
		expect(button.getAttribute("aria-pressed")).toBe("false");
	});
	it("keeps the normal acknowledgement and dismissal path while voice is unavailable", async () => {
		act(() => send("voice-status", { version: 1, status: "unavailable" }));
		result(3, { ...terminal, command: "SENSITIVE TEST TEXT" });
		await screen.findByText("84 ms");
		expect(calls).toHaveBeenCalledWith("presented", { id: 3 });
		expect(
			calls.mock.calls.some(
				([name, payload]) =>
					String(name).includes("speak") ||
					JSON.stringify(payload)?.includes("SENSITIVE TEST TEXT"),
			),
		).toBe(false);
		fireEvent.click(screen.getByRole("button", { name: /Dismiss/ }));
		expect(calls).toHaveBeenCalledWith("dismiss", { id: 3 });
		expect(screen.queryByText("SENSITIVE TEST TEXT")).toBeNull();
	});
	it("offers retry, never a write, for a denied or uncertain result", () => {
		act(() => {
			send("waiting", [1, false]);
			send("fault", [1, "denied"]);
		});
		expect(screen.getByText(/Capture was denied/)).toBeTruthy();
		result(2, { kind: "unknown", reason: "No request" });
		expect(screen.queryByText("Copy…")).toBeNull();
		expect(screen.getByText("No request")).toBeTruthy();
	});
});
