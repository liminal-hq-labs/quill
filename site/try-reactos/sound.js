// The page's sound: the `ac97` package's virtual sound card on the machine, the Sound button and the volume slider, and the choice remembered in this
// browser. The page calls `prepare` from the click that starts a machine (a browser lets sound begin only from a user gesture), `attach` when the
// machine is built and `detach` when it goes (SITE-51, SITE-52, SITE-53).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

// The ?v= is the first 8 hex of the module's SHA-256; tools/stamp-web.py keeps it current (SITE-14).
import { attachAc97, isAc97State, micReason } from "./lib/ac97.js?v=e45d5443";
// kit: begin
import * as kit from "./kit.js?v=1e9363ff";
// kit: end

const STORE = "quill-try-reactos-sound";
const DEFAULTS = { volume: 0.7, muted: false };
// How long a stopped machine leaves the audio output running before it is suspended, so a Reset (which stops and starts at once) keeps one context.
const SUSPEND_AFTER_MS = 1500;

const button = document.querySelector("[data-sound]");
const slider = document.querySelector("[data-volume]");
const readout = document.querySelector("[data-sound-readout]");
const micButton = document.querySelector("[data-mic]");
const micLive = document.querySelector("[data-mic-live]");
const micNote = document.querySelector("[data-mic-note]");
const menu = document.querySelector("[data-sound-menu]");
const menuLabel = menu ? menu.querySelector("span") : null;
const pcBadge = document.querySelector("[data-sound-badge]");
const status = document.querySelector("[data-status]");

// Words the panel adds to the elements the page already holds (the page's markup is not touched): the amber dot on the toolbar button, the
// volume's percentage, and a line of help under the toggles.
const T = {
	micHelp: "Lets a program in the PC hear you. Off until you turn it on.",
	micIsOn: "On. A program in the PC can hear you. Select to turn it off.",
	micNeedsPc: "Start the PC first.",
	micNoCard: "This saved desktop has no sound card.",
	micStays: "The microphone's sound stays in this tab. It turns off when you stop, restart or leave.",
	micOnStatus: "Microphone on. Only the PC in this tab hears it.",
	micOffStatus: "Microphone off.",
	held: "Sound: the browser is holding it back",
	pcMuted: "Sound: the PC has muted itself",
	muted: "Sound: muted",
};
const dot = menu ? document.createElement("span") : null;
if (dot) {
	dot.className = "qp-dot";
	dot.dataset.tone = "part";
	dot.setAttribute("aria-hidden", "true");
	dot.hidden = true;
	menu.append(dot);
}
const percent = slider ? document.createElement("output") : null;
if (percent) {
	percent.className = "qp-percent";
	percent.setAttribute("aria-hidden", "true");
	slider.after(percent);
}
let micHelp = null;
let micName = null;
if (micButton) {
	micName = document.createElement("span");
	micHelp = document.createElement("small");
	micName.append("Microphone", micHelp);
	micButton.replaceChildren(micName);
	if (micNote) {
		const stays = document.createElement("p");
		stays.className = "qp-note";
		stays.textContent = T.micStays;
		micNote.after(stays);
	}
}

let prefs = loadPrefs();
let context = null;
let handle = null;
// "ready" (a card will be or is attached), or "none" (this saved desktop has no sound card). Without Web Audio the card is still attached (a saved
// desktop made with it needs it), and plays nowhere.
let availability = "ready";
let webAudio = supported();
let timer = null;
let suspendTimer = null;

function loadPrefs() {
	try {
		const saved = JSON.parse(localStorage.getItem(STORE) || "null");
		if (saved && typeof saved === "object") {
			const volume = Number(saved.volume);
			return { volume: Number.isFinite(volume) ? Math.min(1, Math.max(0, volume)) : DEFAULTS.volume, muted: saved.muted === true };
		}
	} catch (e) {
		// Storage is blocked or holds something else: the defaults stand.
	}
	return { ...DEFAULTS };
}

function savePrefs() {
	try {
		localStorage.setItem(STORE, JSON.stringify(prefs));
	} catch (e) {
		// Not remembered; the page still works.
	}
}

function supported() {
	return typeof AudioContext === "function";
}

// Called from the click that starts a machine, before anything is awaited: makes the audio context (or wakes it) while the browser still
// counts the click as the visitor's own. Safe to call again and with no machine to follow.
export function prepare() {
	if (suspendTimer !== null) clearTimeout(suspendTimer);
	suspendTimer = null;
	webAudio = supported();
	if (webAudio) {
		try {
			if (!context || context.state === "closed") context = new AudioContext({ sampleRate: 48000, latencyHint: "interactive" });
			if (context.state !== "running") context.resume().catch(() => {});
		} catch (e) {
			context = null;
			webAudio = false;
		}
	}
	show();
}

// `restoring` is whether the machine starts from a saved desktop; `audio` is the card's registers the manifest saved with it (or null). A
// cold boot has no state, so it gets a card to find. A saved desktop made without the card must not get one: its PCI bus has no such slot.
export function attach(emulator, { restoring = false, audio = null } = {}) {
	detach();
	const saved = audio && isAc97State(audio) ? audio : null;
	if (restoring && !saved) {
		availability = "none";
		show();
		return;
	}
	availability = "ready";
	handle = attachAc97(emulator, { state: saved, volume: prefs.volume, muted: prefs.muted, context: webAudio ? context : null, onChange: show, onCodec: kit.update });
	// kit: begin
	kit.attachCard(handle);
	// kit: end
	if (window.tryReactos) window.tryReactos.soundHandle = handle;
	timer = setInterval(show, 1000);
	show();
}

export function detach() {
	if (timer !== null) clearInterval(timer);
	timer = null;
	// kit: begin
	kit.detachCard();
	// kit: end
	if (handle) handle.detach();
	handle = null;
	if (window.tryReactos) window.tryReactos.soundHandle = null;
	availability = "ready";
	if (context && suspendTimer === null) {
		suspendTimer = setTimeout(() => {
			suspendTimer = null;
			if (!handle && context && context.state === "running") context.suspend().catch(() => {});
		}, SUSPEND_AFTER_MS);
	}
	show();
}

function outputState() {
	if (handle) return handle.outputState();
	return context ? context.state : "none";
}

// Sound is off for the visitor when it is muted, at zero, or held back by the browser.
function audible() {
	return !prefs.muted && prefs.volume > 0;
}

function show() {
	// kit: begin
	kit.update();
	// kit: end
	if (button) {
		const usable = availability === "ready" && webAudio;
		const blocked = Boolean(handle) && handle.outputState() !== "running" && handle.outputState() !== "none";
		const on = usable && audible() && !blocked;
		button.disabled = !usable;
		button.setAttribute("aria-pressed", String(on));
		button.textContent = on ? "Sound on" : "Sound off";
		button.title = usable
			? blocked
				? "The browser is holding the sound back. Select to turn it on."
				: on
					? "Select to mute the sound."
					: "Select to turn the sound on."
			: availability === "none"
				? "This saved desktop has no sound card."
				: "This browser cannot play the sound.";
	}
	if (menu) {
		const pcMuted = Boolean(pcBadge) && !pcBadge.hidden;
		const blocked = Boolean(handle) && handle.outputState() !== "running" && handle.outputState() !== "none";
		const usable = availability === "ready" && webAudio;
		const muted = usable && !audible();
		if (menuLabel) menuLabel.textContent = muted ? "Muted" : "Sound";
		menu.setAttribute("aria-label", blocked ? T.held : pcMuted ? T.pcMuted : muted ? T.muted : "Sound");
		if (dot) dot.hidden = !(usable && !muted && (blocked || pcMuted));
	}
	if (slider) {
		slider.disabled = availability !== "ready" || !webAudio;
		if (percent) percent.textContent = Math.round(prefs.volume * 100) + "%";
		slider.value = String(Math.round(prefs.volume * 100));
		slider.setAttribute("aria-valuetext", Math.round(prefs.volume * 100) + " percent" + (prefs.muted ? ", muted" : ""));
	}
	showMic();
	if (readout) {
		const dt = document.createElement("dt");
		dt.textContent = "Sound";
		const dd = document.createElement("dd");
		dd.textContent = describe();
		readout.replaceChildren(dt, dd);
	}
}

// The microphone is never remembered: it starts off on every visit, and it is off again whenever the machine goes. Its button is enabled only while a card
// is attached, and the only thing that asks the browser for it is a press of that button.
let lastMic = "off";
function showMic() {
	if (!micButton) return;
	const state = handle ? handle.micState() : "off";
	const on = state === "on";
	micButton.disabled = !handle;
	micButton.setAttribute("aria-pressed", String(on));
	if (micHelp) micHelp.textContent = !handle ? (availability === "none" ? T.micNoCard : T.micNeedsPc) : on ? T.micIsOn : T.micHelp;
	if (state !== lastMic) {
		if (status && (on || lastMic === "on")) status.textContent = on ? T.micOnStatus : T.micOffStatus;
		lastMic = state;
	}
	micButton.title = !handle ? "Start the machine first. The microphone is off until you select this." : on ? "Select to turn the microphone off." : state === "asking" ? micReason(state) : "Select to turn the microphone on. Nothing it hears leaves this tab.";
	if (micLive) micLive.hidden = !on;
	if (micNote) {
		const reason = !on && state !== "off" ? micReason(state) : "";
		micNote.textContent = reason;
		micNote.hidden = reason === "";
	}
}

function describe() {
	if (availability === "none") return "this saved desktop has no sound card";
	if (!handle) return "off (" + Math.round(prefs.volume * 100) + " percent" + (prefs.muted ? ", muted" : "") + ")";
	const s = handle.stats();
	const parts = [webAudio ? "" : "this browser has no Web Audio", "AC'97 card " + (s.registered ? "in PCI slot " + (s.pciId >> 3) : "waiting for the machine"), "output " + s.output + (s.sink ? " (" + s.sink + ")" : "")];
	parts.push(Math.round(s.volume * 100) + " percent" + (s.muted ? ", muted" : ""));
	if (s.counters) parts.push("guest " + (s.playing ? "playing at " + s.guestRate + " Hz" : "idle") + ", " + s.counters.dmaFrames + " frames taken, " + s.drainedFrames + " dropped unheard");
	parts.push("microphone " + s.mic + (s.recording ? ", the guest is recording" : ""));
	if (s.stateError) parts.push("saved registers refused: " + s.stateError);
	return parts.filter(Boolean).join(", ");
}

// The PC's own muting is the kit's badge; the dot follows it.
// Only a change of the badge's state redraws: the kit sets `hidden` on every update, and redrawing for that would call the kit again.
let pcMutedBefore = false;
if (pcBadge) {
	new MutationObserver(() => {
		if (pcBadge.hidden === !pcMutedBefore) return;
		pcMutedBefore = !pcBadge.hidden;
		show();
	}).observe(pcBadge, { attributes: true, attributeFilter: ["hidden"] });
}

if (button) {
	button.addEventListener("click", async () => {
		const blocked = Boolean(handle) && handle.outputState() !== "running" && handle.outputState() !== "none";
		if (blocked) {
			// The browser held the sound back: this click is the gesture it wanted.
			prefs.muted = false;
			if (handle) {
				handle.setMuted(false);
				await handle.resume();
			}
		} else {
			prefs.muted = audible();
			if (!prefs.muted && prefs.volume === 0) prefs.volume = DEFAULTS.volume;
			if (handle) {
				handle.setMuted(prefs.muted);
				handle.setVolume(prefs.volume);
				if (!prefs.muted) await handle.resume();
			}
		}
		savePrefs();
		show();
	});
}

if (micButton) {
	micButton.addEventListener("click", () => {
		if (!handle) return;
		const state = handle.micState();
		if (state === "on" || state === "asking") handle.stopMicrophone();
		else handle.startMicrophone();
		showMic();
	});
}

// Leaving the page lets the microphone go.
window.addEventListener("pagehide", () => {
	if (handle) handle.stopMicrophone();
});
window.addEventListener("beforeunload", () => {
	if (handle) handle.stopMicrophone();
});

if (slider) {
	slider.addEventListener("input", async () => {
		prefs.volume = Number(slider.value) / 100;
		prefs.muted = false;
		if (handle) {
			handle.setVolume(prefs.volume);
			handle.setMuted(false);
			await handle.resume();
		}
		savePrefs();
		show();
	});
}

show();
