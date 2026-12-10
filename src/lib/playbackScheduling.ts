import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

const UNFOCUSED_INTERVAL = 1000 / 30;
const HIDDEN_INTERVAL = 200;
type WindowActivity = "focused" | "visible" | "hidden";
const listeners = new Set<(activity: WindowActivity) => void>();
let activity: WindowActivity = "focused";
let stopObserving: (() => void) | undefined;

function observeForeground() {
	let focused = document.hasFocus();
	let disposed = false;
	let focusRevision = 0;
	let unlistenNative: (() => void) | undefined;
	const update = () => {
		const next =
			document.visibilityState === "hidden"
				? "hidden"
				: focused
					? "focused"
					: "visible";
		if (next === activity) return;
		activity = next;
		for (const listener of listeners) listener(activity);
	};
	const setFocused = (value: boolean) => {
		focusRevision++;
		focused = value;
		update();
	};
	const onFocus = () => setFocused(true);
	const onBlur = () => setFocused(false);
	window.addEventListener("focus", onFocus);
	window.addEventListener("blur", onBlur);
	document.addEventListener("visibilitychange", update);
	update();
	if (isTauri()) {
		const appWindow = getCurrentWindow();
		void appWindow
			.onFocusChanged(({ payload }) => {
				if (disposed) return;
				setFocused(payload);
			})
			.then(async (unlisten) => {
				if (disposed) {
					unlisten();
					return;
				}
				unlistenNative = unlisten;
				// Subscribe first so focus changes cannot fall between the query and listener setup.
				const revision = focusRevision;
				const value = await appWindow.isFocused();
				// A late initial query must not overwrite a newer focus event.
				if (disposed || revision !== focusRevision) return;
				setFocused(value);
			})
			.catch(() => {});
	}
	return () => {
		disposed = true;
		window.removeEventListener("focus", onFocus);
		window.removeEventListener("blur", onBlur);
		document.removeEventListener("visibilitychange", update);
		unlistenNative?.();
	};
}

/** One shared focus/visibility subscription for the waveform and playback clock. */
function subscribeWindowActivity(listener: (activity: WindowActivity) => void) {
	if (listeners.size === 0) stopObserving = observeForeground();
	listeners.add(listener);
	listener(activity);
	return () => {
		listeners.delete(listener);
		if (listeners.size === 0) {
			stopObserving?.();
			stopObserving = undefined;
		}
	};
}

/** Animate at display cadence when focused, around 30 FPS when visible, and 5 Hz when hidden.
 * React labels keep their requested interval and slow to 5 Hz when hidden. */
export function startPlaybackUpdates(
	update: (frameTime: number, visible: boolean) => void,
	foregroundInterval?: number,
) {
	let frame: number | undefined;
	let timer: number | undefined;
	let windowActivity: WindowActivity = "focused";
	let stopped = false;
	const cancel = () => {
		if (frame !== undefined) cancelAnimationFrame(frame);
		if (timer !== undefined) window.clearTimeout(timer);
		frame = undefined;
		timer = undefined;
	};
	const schedule = () => {
		if (stopped || frame !== undefined || timer !== undefined) return;
		if (windowActivity === "focused" && foregroundInterval === undefined)
			frame = requestAnimationFrame(tick);
		else {
			const interval =
				windowActivity === "hidden"
					? HIDDEN_INTERVAL
					: (foregroundInterval ?? UNFOCUSED_INTERVAL);
			timer = window.setTimeout(tick, interval);
		}
	};
	const tick = (frameTime = performance.now()) => {
		frame = undefined;
		timer = undefined;
		update(frameTime, windowActivity !== "hidden");
		schedule();
	};
	const unsubscribe = subscribeWindowActivity((value) => {
		windowActivity = value;
		cancel();
		// Read the audio clock immediately on return; never replay missed frames.
		update(performance.now(), windowActivity !== "hidden");
		schedule();
	});
	return () => {
		if (stopped) return;
		stopped = true;
		cancel();
		unsubscribe();
	};
}
