// The ReactOS experiment page: starts v86 with the machine the builder panel describes, when asked and not before. Exposes
// window.tryReactos for the measurement harness; the page's own API is the only way input reaches the guest.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

// The ?v= on a module's address is the first 8 hex of its SHA-256; tools/stamp-web.py keeps them current (SITE-14).
import { applyManifest, buildLine, emulatorFiles, loadManifest, refetchFresh } from "./manifest.js?v=d70e20f6";
import * as hostLink from "./host-link.js?v=03e45d56";
import * as sound from "./sound.js?v=414523d2";
import * as power from "./power.js?v=bda0a706";

const player = document.querySelector("[data-player]");
const startButton = player.querySelector("[data-start]");
const startLabel = player.querySelector("[data-start-label]");
let startIcon = null; // the use element of the Start button's icon, set once the icons are in
const stopButton = player.querySelector("[data-stop]");
const fullButton = player.querySelector("[data-fullscreen]");
const resetButton = player.querySelector("[data-reset]");
const coldBootButton = document.querySelector("[data-cold-boot]");
const localCursor = player.querySelector("[data-local-cursor]");
const statusLine = player.querySelector("[data-status]");
const stage = player.querySelector("[data-stage]");
const screen = player.querySelector("[data-screen]");
const form = document.querySelector("[data-config]");
const readout = document.querySelector("[data-readout]");
const buildLineEl = document.querySelector("[data-build]");
const freshLink = document.querySelector("[data-fresh]");
// Menu buttons that exist only while the machine runs (Power, Sound, CD; the Clipboard button's wrapper is host-link.js's).
const runningOnly = ["[data-power-menu]", "[data-sound-menu]", "[data-clip-menu]", "[data-disc-menu]"].map((selector) => player.querySelector(selector));
const coverReason = player.querySelector("[data-cover-reason]");
const coverAlt = player.querySelector("[data-cover-alt]");
const detailsButton = player.querySelector("[data-show-details]");
const debugSection = document.querySelector("[data-debug]");
const diagError = document.querySelector("[data-diag-error]");

// The page's own address: ?debug=1 shows the builder and diagnostics (SITE-134).
const query = new URLSearchParams(location.search);
const DEBUG = query.get("debug") === "1";

// The player shell (site/js/player.js, a classic script that runs before this module): the toolbar, panels, drawer, cover and tips.
const shell = globalThis.QuillPlayer;
const drawer = shell.drawer(document.querySelector(".qp-drawer"));
const toolbar = shell.toolbar(player, { drawer });
const cover = shell.cover(stage);
const status = shell.status(statusLine);
const tips = shell.tips(player.querySelector(".qp-tip"), [
	"Select the screen to type. `Esc` gives your mouse back.",
	{ text: "Copy in the PC with `Ctrl`+`C` and paste on your computer. It works the other way too.", after: "screen" },
	"The Sound button has the volume, and the microphone if a program in the PC needs one.",
	"Restart under Power puts the saved desktop back. Nothing you typed is kept.",
	"The Windows 3.x, slow icon runs inside WineVDM, emulation inside emulation, so it takes a few seconds.",
], "quill-try-tips");
// Privacy is open on the first visit only.
try {
	if (localStorage.getItem("quill-try-seen")) document.querySelector(".try-about details[open]").open = false;
	else localStorage.setItem("quill-try-seen", "1");
} catch (e) {}

// Icons: a button names its icon in data-icon, and a button that opens a panel gets the caret; the sprite is player.js's.
const icon = (name, className) => {
	const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
	svg.setAttribute("aria-hidden", "true");
	if (className) svg.setAttribute("class", className);
	const use = document.createElementNS("http://www.w3.org/2000/svg", "use");
	use.setAttribute("href", "#i-" + name);
	svg.append(use);
	return svg;
};
for (const el of document.querySelectorAll("[data-icon]")) el.prepend(icon(el.getAttribute("data-icon")));
for (const el of player.querySelectorAll(".qp-bar button[aria-expanded]")) el.append(icon("caret", "qp-caret"));
startIcon = startButton.querySelector("use");

const BOOT = { auto: 0, cd: 0x213, hd: 0x132 };
const MB = 1024 * 1024;

let emulator = null;
// The machine's power state, the only thing the buttons and the status line follow (see showPower): "off" (no emulator), "starting"
// (loading, or restoring the desktop), "on", and "shutdown" (the guest powered itself off, or the emulator stopped; the last frame
// stays on the screen and the emulator object is kept until Turn on, Reset or Stop replaces it). SITE-40.
let powerState = "off";
// The first frame of this machine is up (the cover stays until then), and the last way a start failed.
let ready = false;
let phase = "";
let seamsAttached = false;
let unwatchPower = null;
let startedAt = 0;
let tick = null;
// The web-manifest.json the page started from (see manifest.js); settled before Start does anything.
let loadedManifest = { status: "none", manifest: null, url: "", message: "" };
let manifestReady = Promise.resolve();

const stats = {
	startedAt: 0,
	emulatorStartedMs: null,
	ideReads: 0,
	ideReadBytes: 0,
	firstIdeReadMs: null,
	lastIdeReadMs: null,
	screenSizes: [],
	mouseEnabled: false,
	vmwareAbsolute: false,
	downloads: {},
	mips: 0,
};

function say(text) {
	status.say(text);
}

// The cover follows the power state: Start, the download, the shut down screen, a plain reason for a failure. Running shows none.
function showCover() {
	const name = { off: "idle", starting: "loading", on: ready ? "" : "loading", shutdown: "shutdown", error: "error" }[powerState];
	cover.show(name);
	stage.toggleAttribute("data-live", powerState === "on" && ready);
	tips.setActive(powerState === "on" && ready);
}

// The cover's progress: bytes counted while the state downloads, then an indeterminate bar.
function showProgress() {
	if (powerState !== "starting" && !(powerState === "on" && !ready)) return;
	// The saved desktop is the download that matters; the emulator's own files (v86/) are small and come first.
	const big = Object.entries(stats.downloads).filter(([name, d]) => !name.startsWith("v86/") && d.total > MB).map(([, d]) => d);
	const { loaded = 0, total = 0 } = big[0] || {};
	if (total > 0 && loaded < total) cover.progress(loaded / total, (loaded / MB).toFixed(0) + " of " + (total / MB).toFixed(0) + " MB");
	else cover.progress(null, "Starting");
}

// Every control follows the power state and nothing else, so no sequence of events can leave a button out of step with the machine.
function showPower() {
	const on = powerState === "on";
	const shutdown = powerState === "shutdown";
	startIcon.setAttribute("href", "#i-" + ({ shutdown: "power", error: "restart" }[powerState] || "play"));
	startLabel.textContent = { shutdown: "Turn on", starting: "Starting…", error: "Try again" }[powerState] || "Start";
	startButton.disabled = !(powerState === "off" || shutdown || powerState === "error");
	startButton.hidden = on;
	stopButton.disabled = !(on || shutdown);
	resetButton.disabled = !(on || shutdown);
	fullButton.disabled = !on;
	fullButton.hidden = !on;
	for (const button of runningOnly) button.hidden = !on;
	if (coldBootButton) coldBootButton.disabled = powerState === "starting";
	stage.dataset.power = powerState;
	if (!on) localCursor.setAttribute("hidden", "");
	showCover();
	showProgress();
}

function setPower(next) {
	powerState = next;
	showPower();
	render();
}

function canRun() {
	try {
		return typeof WebAssembly === "object" && typeof WebAssembly.instantiate === "function";
	} catch (e) {
		return false;
	}
}

// Fill the panel from the query string, so a run can be named by its URL. The page adds nothing to the address.
function readQuery() {
	for (const el of form.elements) {
		if (!el.name || !query.has(el.name)) continue;
		if (el.type === "checkbox") el.checked = query.get(el.name) !== "0";
		else el.value = query.get(el.name);
	}
}

// A start that failed: the cover says why in plain words (and the status line too); the exact message goes to the builder and the console.
function fail(reason, technical, { alt = false } = {}) {
	coverReason.textContent = reason;
	coverAlt.hidden = !alt;
	detailsButton.hidden = !technical;
	diagError.textContent = technical || "";
	diagError.hidden = !technical;
	if (technical) console.error(technical);
	setPower("error");
	say(reason + (alt ? " The DOS demo is at Try Quill." : ""));
}

// What a failed start means to a visitor (SITE-134: the machinery's words stay in the builder).
function plainReason(error) {
	const message = String((error && error.message) || error);
	if (/different build of the emulator/.test(message)) return "The site is being updated. Try again in a few minutes.";
	if (phase === "emulator") return "Part of the emulator did not download. Check your connection and try again.";
	if (phase === "disk") return "The disk did not finish downloading. Check your connection, then try again.";
	return "The PC could not start. Try again in a few minutes.";
}

// Read web-manifest.json, fill the panel's disk and state from it (the address bar's own fields win) and show its build line.
function loadWebManifest() {
	manifestReady = loadManifest(query.get("manifest") || "", false).then((loaded) => {
		loadedManifest = loaded;
		if (loaded.status === "ready") applyManifest(form, query, loaded);
		else if (loaded.status !== "none") {
			document.querySelector("[data-diag]").open = true;
			fail("The ReactOS demo is not available right now.", loaded.message, { alt: true });
		}
		buildLineEl.textContent = buildLine(loaded);
	});
}

// Replace the browser's copy of the manifest and the emulator files, then load the page again at the same address.
async function forceFresh(event) {
	event.preventDefault();
	say("Fetching fresh copies…");
	await manifestReady;
	await refetchFresh(loadedManifest);
	location.reload();
}

function config(overrides) {
	const c = {
		ram: Number(form.elements.ram.value),
		vga: Number(form.elements.vga.value),
		acpi: form.elements.acpi.checked,
		jit: form.elements.jit.checked,
		cpuid: form.elements.cpuid.value.trim(),
		boot: form.elements.boot.value,
		disk: form.elements.disk.value.trim(),
		cdrom: form.elements.cdrom.value.trim(),
		state: form.elements.state.value.trim(),
		audio: form.elements.audio.value.trim(),
		chunk: Number(form.elements.chunk.value) || 0,
	};
	return Object.assign(c, overrides || {});
}

async function sizeOf(url) {
	const r = await fetch(url, { method: "HEAD" });
	if (!r.ok) throw new Error(url + ": " + r.status);
	return Number(r.headers.get("content-length"));
}

// The disk parts' size when neither the address bar nor the parts' manifest.json says: the size the pipeline makes (tools/make-parts.mjs).
const DEFAULT_CHUNK = 8 * 1024 * 1024;

// The whole file read with range requests, or zstd parts named DIR/START-END.img.zst, as in v86's own ReactOS demo.
// For parts the URL is DIR/.img.zst and DIR/manifest.json holds the image size and the part size; a chunk given in the panel or as
// ?chunk= overrides the manifest (an older part set without a "chunk" field falls back to DEFAULT_CHUNK).
async function asyncImage(url, chunk) {
	const parts = Boolean(chunk) || /\/\.img\.zst$/.test(url);
	if (!parts) return { url, async: true, size: await sizeOf(url) };
	const manifest = await (await fetch(url.replace(/[^/]*$/, "manifest.json"))).json();
	return { url, async: true, size: manifest.size, fixed_chunk_size: chunk || manifest.chunk || DEFAULT_CHUNK, use_parts: true };
}

function render() {
	const now = performance.now();
	const rows = {
		state: emulator ? (emulator.is_running() ? "running" : "stopped") : "off",
		power: powerState,
		"seconds since start": startedAt ? ((now - startedAt) / 1000).toFixed(1) : "-",
		MIPS: stats.mips.toFixed(1),
		"IDE reads": stats.ideReads + " (" + (stats.ideReadBytes / MB).toFixed(1) + " MB)",
		"first IDE read": stats.firstIdeReadMs === null ? "-" : (stats.firstIdeReadMs / 1000).toFixed(2) + " s",
		"video mode": stats.screenSizes.length ? stats.screenSizes.map((s) => s.w + "x" + s.h + "x" + s.bpp).slice(-4).join(", ") : "-",
		"PS/2 mouse": String(stats.mouseEnabled),
		"VMware pointer": String(stats.vmwareAbsolute),
	};
	readout.replaceChildren();
	for (const [k, v] of Object.entries(rows)) {
		const dt = document.createElement("dt");
		dt.textContent = k;
		const dd = document.createElement("dd");
		dd.textContent = v;
		readout.append(dt, dd);
	}
}

let lastInstr = 0;
let lastAt = 0;
function sample() {
	// A stopped emulator under a power state of "on" means the stop event was missed (it is checked here once a second).
	if (powerState === "on" && emulator && startedSeen && !emulator.is_running()) enteredShutdown(emulator);
	if (emulator && emulator.is_running()) {
		const now = performance.now();
		const n = emulator.get_instruction_counter();
		if (lastAt) stats.mips = (n - lastInstr) / ((now - lastAt) / 1000) / 1e6;
		lastInstr = n;
		lastAt = now;
	}
	render();
}

let startedSeen = false;
function hook(e) {
	e.add_listener("emulator-started", () => {
		startedSeen = true;
		stats.emulatorStartedMs = performance.now() - startedAt;
		if (e === emulator && powerState === "on" && !ready) {
			ready = true;
			say("Running. Select the screen to type.");
			showPower();
			// The visitor's own focus stays where it is; only a focus the page lost (the Start it hid) comes to the screen.
			if (!document.activeElement || document.activeElement === document.body) stage.focus({ preventScroll: true });
		}
	});
	e.add_listener("ide-read-end", (a) => {
		const t = performance.now() - startedAt;
		stats.ideReads++;
		stats.ideReadBytes += a[1];
		if (stats.firstIdeReadMs === null) stats.firstIdeReadMs = t;
		stats.lastIdeReadMs = t;
	});
	e.add_listener("screen-set-size", (a) => {
		stats.screenSizes.push({ t: performance.now() - startedAt, w: a[0], h: a[1], bpp: a[2] });
	});
	e.add_listener("mouse-enable", (v) => {
		stats.mouseEnabled = v;
	});
	e.add_listener("vmware-absolute-mouse", (v) => {
		stats.vmwareAbsolute = v;
	});
	e.add_listener("download-progress", (d) => {
		stats.downloads[d.file_name] = { loaded: d.loaded, total: d.total };
	});
}

function syncKeyboard() {
	if (emulator) emulator.keyboard_set_status(stage.contains(document.activeElement));
}

async function start(overrides) {
	const c = config(overrides);
	// First, while the browser still counts the click as the visitor's own: the audio context can only be started from a gesture.
	sound.prepare();
	ready = false;
	phase = "manifest";
	setPower("starting");
	say("Loading the emulator…");
	try {
		await manifestReady;
		// A manifest that was missing may be there now; without one and without a disk named in the builder there is nothing to start.
		if (["missing", "bad"].includes(loadedManifest.status) && !c.disk) {
			loadWebManifest();
			await manifestReady;
			if (["missing", "bad"].includes(loadedManifest.status)) return;
			Object.assign(c, config(overrides));
		}
		const run = form.elements.run.value.trim();
		// The saved state belongs to the emulator build the manifest names; it is used only when the state is the manifest's own.
		const named = loadedManifest.status === "ready" && c.state && new URL(c.state, location.href).pathname.endsWith(loadedManifest.manifest.state.split("/").pop());
		phase = "emulator";
		const files = await emulatorFiles(named ? loadedManifest.manifest : null, run ? "run=" + encodeURIComponent(run) : "", false);
		const { V86 } = await import(files.libv86);
		phase = "disk";
		const opts = {
			wasm_path: files.wasm,
			memory_size: c.ram * MB,
			vga_memory_size: c.vga * MB,
			screen: { container: screen },
			bios: { url: files.bios },
			vga_bios: { url: files.vgabios },
			acpi: c.acpi,
			disable_jit: !c.jit,
			boot_order: BOOT[c.boot] || 0,
			autostart: true,
			// A browser tab has no network, so the PC has no network card: without this v86 gives it an NE2000, and ReactOS shows a "Local Area Connection" in its tray. A state saved with the card restores without it (the tray icon stays until the state is rebuilt without one).
			net_device: { type: "none" },
			disable_speaker: true,
			disable_mouse: !LEGACY_MOUSE, // the page's own handler below sends the pointer (locked or followed, one packet a frame)
		};
		if (c.cpuid) opts.cpuid_level = Number(c.cpuid);
		if (c.disk) opts.hda = await asyncImage(c.disk, c.chunk);
		if (c.cdrom) opts.cdrom = await asyncImage(c.cdrom);
		if (c.state) opts.initial_state = { url: c.state };
		let audio = named ? loadedManifest.manifest.audio || null : null;
		if (c.audio) audio = await (await fetch(c.audio)).json();
		phase = "";
		startedAt = performance.now();
		stats.startedAt = startedAt;
		say("Starting…");
		startedSeen = false;
		emulator = new V86(opts);
		hook(emulator);
		syncKeyboard();
		hostLink.attach(emulator, { restored: !!c.state });
		// The card's saved registers belong to the state they were taken with: the manifest's own, or the file named in the panel. Any other
		// saved state has none, and so gets no card (its PCI bus has no such slot).
		sound.attach(emulator, { restoring: Boolean(c.state), audio });
		seamsAttached = true;
		const machine = emulator;
		unwatchPower = power.watch(machine, () => enteredShutdown(machine));
		window.tryReactos.emulator = emulator;
		window.tryReactos.config = c;
		tick = setInterval(sample, 1000);
		pointer.calibrated = false;
		// A saved desktop is running when its first frame is up (see hook); a full boot has no such moment, so its words stay.
		ready = !c.state;
		setPower("on");
		say(c.state ? "Starting the PC…" : "Starting ReactOS from its disk. This takes a few minutes.");
	} catch (error) {
		await teardown();
		fail(plainReason(error), error.message);
		throw error;
	}
}

// The machine is gone for good: release everything that belongs to it. Safe to call with no machine.
async function teardown() {
	clearInterval(tick);
	if (unwatchPower) unwatchPower();
	unwatchPower = null;
	if (seamsAttached) {
		hostLink.detach();
		sound.detach();
		seamsAttached = false;
	}
	if (pointer.following) stopFollowing();
	if (document.pointerLockElement) document.exitPointerLock();
	const gone = emulator;
	emulator = null;
	window.tryReactos.emulator = null;
	if (gone) {
		try {
			await gone.destroy();
		} catch (e) {
			// Already gone.
		}
	}
}

// The guest powered itself off (Shut Down) or the emulator stopped. v86 keeps running a guest that has finished Shut Down, so the
// page stops it, keeps the last frame, and lets the visitor turn it on again; the buttons follow (showPower).
function enteredShutdown(machine) {
	if (machine !== emulator || powerState !== "on") return;
	powerState = "shutdown";
	try {
		Promise.resolve(machine.stop()).catch(() => {});
	} catch (e) {
		// Already stopped.
	}
	if (unwatchPower) unwatchPower();
	unwatchPower = null;
	if (seamsAttached) {
		hostLink.detach();
		sound.detach();
		seamsAttached = false;
	}
	if (pointer.following) stopFollowing();
	if (document.pointerLockElement) document.exitPointerLock();
	showPower();
	say(window.tryReactos.config && window.tryReactos.config.state ? "The PC is off. Turn on brings the saved desktop back." : "The PC is off. Turn on starts it again from the beginning.");
	render();
}

// Start, and Turn on after a shut down: the same machine again from the same settings, through the normal path.
async function startOrTurnOn(overrides) {
	if (powerState === "starting") return;
	if (emulator) await teardown();
	await start(overrides);
}

// The diagnostics panel's way to a full boot of the disk, whatever the saved desktop is.
function coldBoot() {
	return startOrTurnOn({ state: "" });
}

async function stop() {
	if (!emulator || powerState === "starting") return;
	// The machine is released at once (its destroy finishes in the background), so the buttons never wait on it.
	const released = teardown();
	setPower("off");
	say("Stopped. What you typed is gone.");
	await released;
}

// Back to the saved desktop (or a fresh boot when there is no state URL) without reloading the page: the machine is rebuilt from
// the same settings, and the browser already holds the downloaded files.
async function reset() {
	if (!emulator || powerState === "starting") return;
	setPower("starting");
	say("Resetting…");
	await teardown();
	stats.ideReads = 0;
	stats.ideReadBytes = 0;
	stats.firstIdeReadMs = null;
	stats.screenSizes.length = 0;
	await start().catch(() => {});
}

function download(name, blob) {
	const a = document.createElement("a");
	a.href = URL.createObjectURL(blob);
	a.download = name;
	a.click();
	setTimeout(() => URL.revokeObjectURL(a.href), 5000);
}

// Typing into the guest, mouse moves and clicks: all through the emulator's own API.
const input = {
	key(codes) {
		emulator.keyboard_send_scancodes(codes);
	},
	text(s) {
		emulator.keyboard_send_text(s);
	},
	mouseDelta(dx, dy) {
		emulator.bus.send("mouse-delta", [dx, -dy]);
	},
	mouseClick(left, middle, right) {
		emulator.bus.send("mouse-click", [left, middle, right]);
	},
};

// The pointer. v86's own mouse adapter is off; this one has two ways to move the guest pointer, and differs from v86's in five ways.
//
// Lock (the default): a click on the screen locks the system pointer and the moves it reports are sent as relative counts. Every
// coalesced move the browser has is counted (getCoalescedEvents). A move is scaled by how large the screen is shown, so the guest
// pointer crosses the picture as far as the hand moves the system pointer (the stage can be 360 CSS pixels wide on a phone and 1024
// pixels of guest screen). ?speed=N multiplies that (default 1.5; 1 is exact). ?lock=raw asks for unadjusted counts, without the
// system's acceleration. The counts of one animation frame go out as one PS/2 packet with both axes (or several, when the move is
// longer than a packet carries): a diagonal stays diagonal however small the browser's moves are, and a fast hand cannot fill the
// guest's input queue (the guest keeps about 100 packets and drops the rest of a burst).
//
// Follow (?mouse=follow, and the default in Firefox on Linux): no pointer lock. The guest pointer is moved to the place under the
// system pointer, frame by frame, from the system pointer's absolute position. Firefox on Wayland reports a locked pointer's moves as
// whole device pixels, each move cut to an integer on its own (widget/gtk/nsWindowWayland.cpp), so the slower axis of a slow
// diagonal is dropped and the guest pointer moves in horizontal and vertical runs; the absolute position has no such loss. The guest
// is relative with no acceleration (one count is one pixel, see guest/polish/) and clamps at the edges, so the position is dead
// reckoning: selecting the screen, and entering it again, parks the guest pointer in a corner and moves it to the system pointer.
// ?mouse=lock forces the lock, ?mouse=v86 turns the page's handler off and uses v86's own mouse adapter (for comparing).
//
// ?cursor=local draws an arrow that follows the hand at once, at the dead-reckoned guest position. The first lock parks the guest
// pointer in a corner and moves it to the centre to calibrate. The guest still draws its own arrow, one frame or so behind, unless
// the transparent scheme in guest/polish/ is applied.
const ua = navigator.userAgent;
let MOUSE_MODE = ["v86", "lock", "follow"].includes(query.get("mouse")) ? query.get("mouse") : /Firefox\//.test(ua) && /Linux/.test(ua) && !/Android/.test(ua) ? "follow" : "lock";
const LEGACY_MOUSE = MOUSE_MODE === "v86";
let FOLLOW = MOUSE_MODE === "follow";
const pointer = {
	mode: MOUSE_MODE,
	speed: Number(query.get("speed")) || 1.5,
	raw: query.get("lock") === "raw",
	local: query.get("cursor") === "local",
	x: 0,
	y: 0,
	calibrated: false,
	residX: 0,
	residY: 0,
	// Counts waiting for the next animation frame, and how many packets have gone to the guest.
	pendX: 0,
	pendY: 0,
	frame: 0,
	packets: 0,
	// Follow: the screen was selected (and is not deselected by a click elsewhere), and the system pointer is over it.
	following: false,
	inside: false,
	buttons: 0,
	events: 0,
	lastTouch: null,
};

function guestSize() {
	const c = screen.querySelector("canvas");
	return { w: c && c.width ? c.width : 1024, h: c && c.height ? c.height : 768, canvas: c };
}

// Where the guest's screen is shown, in CSS pixels relative to the viewport (the canvas can be letterboxed).
function shownRect(g) {
	const r = g.canvas.getBoundingClientRect();
	const w = Math.min(r.width, (r.height * g.w) / g.h);
	const h = (w * g.h) / g.w;
	return { left: r.left + (r.width - w) / 2, top: r.top + (r.height - h) / 2, w, h };
}

// How many guest pixels one CSS pixel of the page's pointer covers, from how large the picture is shown.
function cssToGuest() {
	const g = guestSize();
	if (!g.canvas) return 1;
	const s = shownRect(g);
	return s.w > 0 ? g.w / s.w : 1;
}

function placeLocalCursor() {
	if (!pointer.local || !pointer.calibrated) return;
	const g = guestSize();
	if (!g.canvas) return;
	const s = shownRect(g);
	const sr = stage.getBoundingClientRect();
	localCursor.style.transform = "translate(" + (s.left - sr.left + (pointer.x * s.w) / g.w).toFixed(2) + "px," + (s.top - sr.top + (pointer.y * s.h) / g.h).toFixed(2) + "px) scale(" + (s.w / g.w).toFixed(3) + ")";
	localCursor.style.transformOrigin = "0 0";
	localCursor.removeAttribute("hidden");
}

// Send what the frame collected: both axes in one packet, split only when a packet's signed byte cannot carry it.
function flushMove() {
	pointer.frame = 0;
	if (!emulator) return;
	let rx = pointer.pendX;
	let ry = pointer.pendY;
	pointer.pendX = 0;
	pointer.pendY = 0;
	while (rx || ry) {
		const sx = Math.max(-120, Math.min(120, rx));
		const sy = Math.max(-120, Math.min(120, ry));
		emulator.bus.send("mouse-delta", [sx, -sy]);
		pointer.packets++;
		rx -= sx;
		ry -= sy;
	}
}

// Count whole guest pixels, remember the fraction, follow the guest's position (it clamps at the edges), send on the next frame.
function sendMove(dx, dy) {
	if (!emulator) return;
	const g = guestSize();
	pointer.residX += dx;
	pointer.residY += dy;
	const ix = Math.trunc(pointer.residX);
	const iy = Math.trunc(pointer.residY);
	if (!ix && !iy) return;
	pointer.residX -= ix;
	pointer.residY -= iy;
	pointer.pendX += ix;
	pointer.pendY += iy;
	if (!pointer.frame) pointer.frame = requestAnimationFrame(flushMove);
	pointer.x = Math.max(0, Math.min(g.w - 1, pointer.x + ix));
	pointer.y = Math.max(0, Math.min(g.h - 1, pointer.y + iy));
	pointer.events++;
	placeLocalCursor();
}

// Park the guest pointer in the top-left corner: afterwards the position is known. Counts not yet sent are dropped (the park
// covers them).
function park() {
	const g = guestSize();
	if (pointer.frame) cancelAnimationFrame(pointer.frame);
	pointer.frame = 0;
	pointer.pendX = 0;
	pointer.pendY = 0;
	for (let n = 0; n < Math.ceil(g.w / 100) + 1; n++) emulator.bus.send("mouse-delta", [-100, 0]);
	for (let n = 0; n < Math.ceil(g.h / 100) + 1; n++) emulator.bus.send("mouse-delta", [0, 100]);
	pointer.x = 0;
	pointer.y = 0;
	pointer.residX = 0;
	pointer.residY = 0;
	pointer.calibrated = true;
}

// Lock: park, then move to the middle.
function calibrate() {
	const g = guestSize();
	park();
	sendMove(g.w / 2, g.h / 2);
}

// Follow: the guest pixel under the system pointer, and a move there.
function followTo(e) {
	const g = guestSize();
	if (!g.canvas) return;
	const s = shownRect(g);
	const tx = Math.max(0, Math.min(g.w - 1, Math.round(((e.clientX - s.left) * g.w) / s.w)));
	const ty = Math.max(0, Math.min(g.h - 1, Math.round(((e.clientY - s.top) * g.h) / s.h)));
	sendMove(tx - pointer.x, ty - pointer.y);
}

function startFollowing(e) {
	pointer.following = true;
	pointer.inside = true;
	stage.style.cursor = "none";
	park();
	followTo(e);
}

function stopFollowing() {
	pointer.following = false;
	stage.style.removeProperty("cursor");
	if (pointer.buttons) emulator && emulator.bus.send("mouse-click", [false, false, false]);
	pointer.buttons = 0;
}

function lockPointer() {
	if (!emulator) return;
	const el = document.body;
	const ask = pointer.raw ? el.requestPointerLock({ unadjustedMovement: true }) : el.requestPointerLock();
	Promise.resolve(ask).catch(() => el.requestPointerLock && el.requestPointerLock());
}

// The guest has the pointer: locked to the page, or followed while over the screen.
function captured() {
	return !!emulator && (!!document.pointerLockElement || (pointer.following && pointer.inside));
}

function pointerActive(e) {
	return !!emulator && (document.pointerLockElement || stage.contains(e.target));
}

function onMove(e) {
	if (!emulator) return;
	if (FOLLOW) {
		if (pointer.following && pointer.inside) followTo(e);
		return;
	}
	if (!document.pointerLockElement) return;
	const k = pointer.speed * (pointer.raw ? 1 : cssToGuest());
	const list = typeof e.getCoalescedEvents === "function" ? e.getCoalescedEvents() : [];
	if (list.length) for (const ev of list) sendMove(ev.movementX * k, ev.movementY * k);
	else sendMove(e.movementX * k, e.movementY * k);
}

function sendButtons(e) {
	pointer.buttons = e.buttons;
	emulator.bus.send("mouse-click", [!!(e.buttons & 1), !!(e.buttons & 4), !!(e.buttons & 2)]);
}

// Touch: a drag moves the guest pointer by the finger's distance, a short tap clicks.
function onTouch(e) {
	if (!emulator || !stage.contains(e.target)) return;
	const t = e.changedTouches[e.changedTouches.length - 1];
	if (e.type === "touchstart") pointer.lastTouch = { x: t.clientX, y: t.clientY, at: performance.now(), moved: 0 };
	else if (pointer.lastTouch && e.type === "touchmove") {
		const k = pointer.speed * cssToGuest();
		sendMove((t.clientX - pointer.lastTouch.x) * k, (t.clientY - pointer.lastTouch.y) * k);
		pointer.lastTouch.moved += Math.abs(t.clientX - pointer.lastTouch.x) + Math.abs(t.clientY - pointer.lastTouch.y);
		pointer.lastTouch.x = t.clientX;
		pointer.lastTouch.y = t.clientY;
		e.preventDefault();
	} else if (pointer.lastTouch && e.type === "touchend") {
		if (pointer.lastTouch.moved < 8 && performance.now() - pointer.lastTouch.at < 300) {
			emulator.bus.send("mouse-click", [true, false, false]);
			setTimeout(() => emulator && emulator.bus.send("mouse-click", [false, false, false]), 60);
		}
		pointer.lastTouch = null;
	}
}

function hookPointer() {
	document.addEventListener("pointermove", onMove, { passive: true });
	document.addEventListener("pointerlockchange", () => {
		if (!emulator) return;
		const locked = !!document.pointerLockElement;
		emulator.bus.send("mouse-pointer-lock", locked);
		if (locked && pointer.local && !pointer.calibrated) calibrate();
		if (locked) placeLocalCursor();
		else if (pointer.buttons) emulator.bus.send("mouse-click", [false, false, false]);
	});
	// Follow's listeners are always there, since Settings can switch the mode while the page runs; they do nothing unless the guest is being followed.
	// A mouse (not a finger) entering the screen again: the guest pointer may have stopped at an edge, so park and move.
	stage.addEventListener("pointerenter", (e) => {
		if (e.pointerType !== "mouse" || !emulator || !pointer.following) return;
		pointer.inside = true;
		park();
		followTo(e);
	});
	stage.addEventListener("pointerleave", (e) => {
		if (e.pointerType === "mouse") pointer.inside = false;
	});
	// A click outside the screen gives the pointer back to the page.
	window.addEventListener("mousedown", (e) => { if (pointer.following && !stage.contains(e.target)) stopFollowing(); }, true);
	window.addEventListener("mousedown", (e) => { if (pointerActive(e) && captured()) { sendButtons(e); e.preventDefault(); } });
	window.addEventListener("mouseup", (e) => { if (emulator && (captured() || pointer.buttons)) { sendButtons(e); e.preventDefault(); } });
	window.addEventListener("wheel", (e) => {
		if (!pointerActive(e) || !captured()) return;
		emulator.bus.send("mouse-wheel", [e.deltaY < 0 ? 1 : e.deltaY > 0 ? -1 : 0, 0]);
		e.preventDefault();
	}, { passive: false });
	window.addEventListener("contextmenu", (e) => { if (emulator && stage.contains(e.target)) e.preventDefault(); });
	window.addEventListener("touchstart", onTouch, { passive: true });
	window.addEventListener("touchmove", onTouch, { passive: false });
	window.addEventListener("touchend", onTouch, { passive: true });
	window.addEventListener("resize", placeLocalCursor);
}

window.tryReactos = {
	stateName: new URLSearchParams(location.search).get("statename") || "state",
	emulator: null,
	config: null,
	stats,
	start,
	stop,
	input,
	reset,
	turnOn: startOrTurnOn,
	coldBoot,
	powerState: () => powerState,
	pointer,
	canvas: () => screen.querySelector("canvas"),
	instructions: () => (emulator ? emulator.get_instruction_counter() : 0),
	elapsedMs: () => (startedAt ? performance.now() - startedAt : 0),
};

// The guest draws a fixed number of pixels (1024 x 768). Shown at a fractional number of device pixels per guest pixel, sharp
// sampling stretches some columns more than others, which squishes the glyphs; so the picture is scaled smoothly, and sharp pixels
// are used only when the ratio is a whole number. ?scale=crisp forces sharp pixels, ?scale=smooth forces smoothing, and ?scale=int
// sizes the screen to the largest whole-number multiple that fits (letterboxed), which is exact on any display.
const SCALE_KEY = "quill-try-reactos-scale";
function scaleMode() {
	if (query.has("scale")) return query.get("scale");
	try {
		return localStorage.getItem(SCALE_KEY) || "";
	} catch (e) {
		return "";
	}
}

function updateScale() {
	const c = screen.querySelector("canvas");
	if (!c || !c.width) return;
	const mode = scaleMode();
	c.style.removeProperty("width");
	c.style.removeProperty("height");
	if (mode === "int") {
		const fit = (stage.getBoundingClientRect().width * devicePixelRatio) / c.width;
		const n = Math.max(1, Math.floor(fit));
		c.style.setProperty("width", (c.width * n) / devicePixelRatio + "px", "important");
		c.style.setProperty("height", (c.height * n) / devicePixelRatio + "px", "important");
		c.classList.add("crisp");
		c.style.imageRendering = "pixelated";
		return;
	}
	const ratio = (c.getBoundingClientRect().width * devicePixelRatio) / c.width;
	const whole = ratio >= 1 && Math.abs(ratio - Math.round(ratio)) < 0.02;
	const crisp = mode === "crisp" || (mode !== "smooth" && whole);
	c.classList.toggle("crisp", crisp);
	// v86 sets image-rendering inline, which beats the stylesheet.
	c.style.imageRendering = crisp ? "pixelated" : "auto";
}

// Settings: the mouse's mode and speed, and how the screen is scaled. The address still names a visit's choice; these change it for the page.
function setMouseMode(mode) {
	if (LEGACY_MOUSE || mode === MOUSE_MODE) return;
	if (document.pointerLockElement) document.exitPointerLock();
	if (pointer.following) stopFollowing();
	MOUSE_MODE = mode;
	FOLLOW = mode === "follow";
	pointer.mode = mode;
}

function bindSettings() {
	const mouse = document.querySelectorAll("input[name=mouse]");
	for (const radio of mouse) {
		radio.checked = radio.value === MOUSE_MODE;
		radio.disabled = LEGACY_MOUSE;
		radio.addEventListener("change", () => radio.checked && setMouseMode(radio.value));
	}
	const speed = document.querySelector("[data-speed-input]");
	const speedOut = document.querySelector("[data-speed]");
	speed.value = String(pointer.speed);
	speedOut.textContent = pointer.speed.toFixed(1);
	speed.addEventListener("input", () => {
		pointer.speed = Number(speed.value);
		speedOut.textContent = pointer.speed.toFixed(1);
	});
	for (const radio of document.querySelectorAll("input[name=scale]")) {
		radio.checked = radio.value === scaleMode();
		radio.disabled = query.has("scale");
		radio.addEventListener("change", () => {
			try {
				localStorage.setItem(SCALE_KEY, radio.value);
			} catch (e) {
				// Not remembered; the page still works.
			}
			updateScale();
		});
	}
	document.querySelector("[data-tips-show]").addEventListener("click", () => tips.show());
}

// The PC takes every key, Tab included, so a visitor with a keyboard only could not leave it, and a screen that is a tab stop would stop the Tab order there.
// Shift+Esc moves the keyboard between the page and the PC: on the screen it goes to the toolbar; anywhere else (outside a panel or the drawer) it goes to the screen.
window.addEventListener(
	"keydown",
	(event) => {
		if (event.key !== "Escape" || !event.shiftKey || event.ctrlKey || event.altKey || event.metaKey || stage.dataset.power !== "on") return;
		const inStage = stage.contains(event.target);
		if (!inStage && event.target instanceof Element && event.target.closest('dialog, [role="dialog"], input, textarea, select')) return;
		event.preventDefault();
		event.stopImmediatePropagation();
		if (inStage) {
			const stop = player.querySelector('[role="toolbar"] button[tabindex="0"]') || player.querySelector('[role="toolbar"] button:not([hidden])');
			if (stop) stop.focus();
			say("The keyboard is back on the page. Shift+Esc gives it to the PC again.");
		} else {
			stage.focus({ preventScroll: true });
			say("The PC has the keyboard. Shift+Esc gives it back to the page.");
		}
	},
	true,
);

// While the screen does not have the focus the guest does not get the keys: Enter or Space on a toolbar button, or Esc closing a panel, must not reach the PC.
function guardKeyboard() {
	stage.addEventListener("focusin", syncKeyboard);
	stage.addEventListener("focusout", () => setTimeout(syncKeyboard, 0));
}

if (!canRun()) {
	cover.show("nowasm");
	startButton.disabled = true;
	say("This browser can't run the emulator.");
} else {
	readQuery();
	loadWebManifest();
	if (DEBUG) {
		debugSection.hidden = false;
		document.querySelector("[data-debug-link]").hidden = false;
	}
	if (freshLink) freshLink.addEventListener("click", forceFresh);
	const begin = () => startOrTurnOn().catch(() => {});
	for (const button of [startButton, ...player.querySelectorAll("[data-start-cover], [data-turnon-cover]")]) button.addEventListener("click", begin);
	if (coldBootButton) coldBootButton.addEventListener("click", () => coldBoot().catch(() => {}));
	detailsButton.addEventListener("click", () => {
		debugSection.hidden = false;
		document.querySelector("[data-diag]").open = true;
		diagError.scrollIntoView({ block: "center" });
	});
	const stopIt = () => {
		toolbar.close(false);
		stop();
		startButton.focus();
	};
	stopButton.addEventListener("click", stopIt);
	player.querySelector("[data-stop-cover]").addEventListener("click", stopIt);
	fullButton.addEventListener("click", () => {
		if (stage.requestFullscreen) stage.requestFullscreen().catch(() => say("This browser kept full screen for itself."));
	});
	stage.addEventListener("click", (e) => {
		tips.ready("screen");
		if (!emulator || powerState !== "on" || document.pointerLockElement) return;
		if (LEGACY_MOUSE) emulator.lock_mouse();
		else if (FOLLOW) {
			if (!pointer.following) startFollowing(e);
		} else lockPointer();
	});
	new ResizeObserver(updateScale).observe(stage);
	window.addEventListener("resize", updateScale);
	setInterval(updateScale, 1000);
	const resetIt = () => {
		toolbar.close(false);
		reset();
		stage.focus({ preventScroll: true });
	};
	resetButton.addEventListener("click", resetIt);
	player.querySelector("[data-reset-cover]").addEventListener("click", resetIt);
	if (!LEGACY_MOUSE) hookPointer();
	bindSettings();
	guardKeyboard();
	document.querySelector("[data-screenshot]").addEventListener("click", () => {
		window.tryReactos.canvas().toBlob((b) => b && download("reactos.png", b));
	});
	document.querySelector("[data-save-state]").addEventListener("click", async () => {
		if (!emulator) return;
		// A state saved with bytes waiting in the serial port restores with a helper that cannot hear the page (SITE-91).
		const quiet = hostLink.saveCheck();
		if (!quiet.ok) {
			say(quiet.why);
			return;
		}
		say("Saving state…");
		const s = await emulator.save_state();
		download("state.bin", new Blob([s]));
		say("State saved (" + (s.byteLength / MB).toFixed(1) + " MB, uncompressed).");
	});
	setInterval(showProgress, 250);
	showPower();
	render();
}
