// The page's Host Link Kit glue: what the PC's helper says about its sound, system and power, and the controls that act on it. It draws into slots the page
// already has: Shut down the PC into the Power panel ([data-kit-power]), the drive and its two buttons into the CD panel ([data-kit-disc]), the sharing
// switches and Keep in step into Settings ([data-kit-switches], [data-kit-step]), a line about Keep in step into the Sound panel ([data-kit-sound]), and the
// PC's own rows and the test sound into the debug view ([data-kit-diag]). host-link.js hands over the link and the emulator; the sound card is read through
// window.tryReactos.soundHandle when it is there. Nothing is asked or kept and no timer runs while the debug view is closed or hidden, and nothing leaves the
// tab (SITE-124, SITE-125, SITE-127, SITE-128). The rules are in kit-rules.js. It also sets the PC's clock to the visitor's own time and zone, when the link
// comes up and every 15 minutes after (SITE-142).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

// The ?v= is the first 8 hex of the module's SHA-256; tools/stamp-web.py keeps it current (SITE-14).
import { createTimeAskLimiter, hasChannel, hasFeature, hostFields, isTimeAsk, logLevelFields, parseCaps, parseDevices, parseLogLine, parseMixer, parsePlayed, parsePowerEnding, parseSysInfo, parseWatch, playFields, powerRequest, setFields, setRtcToLocal, statsFields, SYS_GET, TIME_SET_MS, timeSetFields } from "./vendor/v86-host-link/host-link.js?v=aa21d356";
import { T, HELLO_WAIT_MS, hostMic, codecWrite, createLogBuffer, createPoller, createStep, describePc, driveText, fill, hostOutput, mixerMessage, shutdownReason, sliderMoved, speakerVolume, switchBoard, switchedOff, switchedOn, systemLines, unmuteRequest, GROUPS } from "./kit-rules.js?v=42397266";

const KIT_ISO = new URL("./vendor/v86-host-link/kit/hostlink-kit.iso", import.meta.url);
const STATS_MS = 500;
const $ = (selector) => document.querySelector(selector);
const el = (tag, props = {}, ...children) => {
	const node = Object.assign(document.createElement(tag), props);
	node.append(...children);
	return node;
};
// The player's icons are a sprite in the page (player.js); an item names one and gets the same svg the page's own buttons have.
const icon = (name) => {
	const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
	svg.setAttribute("aria-hidden", "true");
	const use = document.createElementNS("http://www.w3.org/2000/svg", "use");
	use.setAttribute("href", "#i-" + name);
	svg.append(use);
	return svg;
};
// An item of a panel: its icon, its name and a line of small print under it (which is also where a greyed item says why).
const item = (iconName, label, hint) => {
	const small = el("small", { textContent: hint });
	const button = el("button", { type: "button", className: "qp-item" }, icon(iconName), el("span", {}, label, small));
	return { button, small };
};
// A slot of the page. A page without one still works: what is drawn goes into a node that is not in the document.
const slot = (name) => $("[data-kit-" + name + "]") || document.createElement("div");
// A short result is said on the status line for a few seconds (a panel that is closed is not announced), unless the line has moved on by then.
const ECHO_MS = 5000;
let echoed = null;
function echo(text) {
	const line = $("[data-status]");
	if (!line || !text) return;
	if (!echoed || line.textContent !== echoed.text) echoed = { base: line.textContent, text: "", timer: null };
	const mine = echoed;
	clearTimeout(mine.timer);
	mine.text = text;
	line.textContent = text;
	mine.timer = setTimeout(() => {
		if (line.textContent === text) line.textContent = mine.base;
		if (echoed === mine) echoed = null;
	}, ECHO_MS);
}

let k = null; // the live state of the glue, null while no machine is attached

const fresh = (host, emulator) => ({
	host,
	emulator,
	board: null,
	step: createStep(),
	pc: { devices: null, mixer: null },
	sys: null,
	log: createLogBuffer(200),
	level: "info",
	poll: null,
	stepTimer: null,
	watch: { open: false, at: 0, last: 0, timer: null },
	test: null,
	timeSentAt: null,
	born: performance.now(),
	// A CD named in the address (the debug form's CD URL) is in the drive from the start.
	disc: $("[data-config] [name=cdrom]") && $("[data-config] [name=cdrom]").value ? "other" : "empty",
	lastHost: null,
	lastCodec: null,
	off: false,
	pending: null,
	ui: {},
	undo: [],
});

const card = () => (window.tryReactos && window.tryReactos.soundHandle) || null;
const slider = () => $("[data-volume]");
// The debug view is open when its panel is and the view itself is not hidden: a visitor's page never asks the PC for its system or log.
const diagOpen = () => {
	const diag = $("[data-diag]");
	const view = $("[data-debug]");
	return Boolean(diag && diag.open && !(view && view.hidden));
};

// Whether both sides list the channel (and the helper the feature).
function peer(channel, feature) {
	const s = k.host.stats();
	if (s.state !== "ready" || !s.peer) return false;
	if (!hasChannel(parseCaps(s.peer.caps), channel) || !parseCaps(k.host.link.caps).channels.has(channel)) return false;
	return !feature || hasFeature(parseCaps(s.peer.caps), feature);
}
const send = (channel, op, fields, data) => (k.host.stats().state === "ready" ? k.host.send(channel, op, fields, data) : null);

// ---- the visitor's time ----

// Moves the PC's clock to the visitor's wall time and tells the helper the zone's offset: the helper's time module sets the zone, which makes the PC read the
// clock again. A PC with no time module is left alone (its clock is then the moment its state was saved).
function sendTime() {
	if (!k || !peer("time", "time-zone")) return;
	const now = new Date();
	setRtcToLocal(k.emulator, now);
	if (send("time", "set", timeSetFields(now)) !== null) k.timeSentAt = now.getTime();
}
// The PC can ask for the time (the Clock tab's "Set from the page now", or a tray that started after the last one): the answer is the same as on a hello,
// at most once in two seconds. An ask inside the window of the one before is answered once, when the window ends (the library's limiter says how long to wait).
const timeAskDelay = createTimeAskLimiter();
// A background tab's timers are slowed, and a laptop that slept has missed several: coming back to the tab sets the time again when one is due.
function onVisible() {
	if (document.visibilityState === "visible" && k && (k.timeSentAt === null || Date.now() - k.timeSentAt >= TIME_SET_MS)) sendTime();
}

// ---- messages from the PC ----

function onMessage(m) {
	if (!k) return;
	if (isTimeAsk(m)) {
		const wait = timeAskDelay();
		if (wait === 0) sendTime();
		else if (wait !== null) setTimeout(sendTime, wait);
		return;
	}
	if (m.channel === "audio") {
		if (m.op === "devices") k.pc.devices = parseDevices(m);
		else if (m.op === "mixer") {
			const mixer = parseMixer(m);
			if (!mixer) return;
			k.pc.mixer = mixer;
			applyStep(mixerMessage(k.step, mixer));
		} else if (m.op === "watch") {
			const state = parseWatch(m);
			if (state === null) return;
			k.watch.open = state === "open";
			k.lastHost = null;
			if (k.watch.open) {
				k.watch.at = performance.now();
				k.watch.last = 0;
				if (k.watch.timer === null) k.watch.timer = setInterval(watchTick, STATS_MS);
			}
		} else if (m.op === "played") {
			const played = parsePlayed(m);
			if (played && k.test && played.sound === "test") {
				k.test.played = played.ok;
				if (!played.ok) endTest(T.testFailed);
			}
		}
	} else if (m.channel === "sys") {
		const info = parseSysInfo(m);
		if (info && diagOpen()) k.sys = info;
	} else if (m.channel === "log") {
		const line = parseLogLine(m);
		if (line) k.log.push(line);
	} else if (m.channel === "power") {
		const ending = parsePowerEnding(m);
		if (ending) setNote("power", T.ending[ending.kind], true);
	} else if (m.channel === "ctl" && m.op === "error" && k.pending && Number(m.fields.id) === k.pending.id) setNote("power", T.shutdownRefused, true);
	draw();
}

// ---- the sound: Keep in step, the badge, the test sound, audio host ----

function applyStep(result) {
	k.step = result.state;
	if (result.slider !== undefined && slider()) {
		slider().value = String(result.slider);
		k.mute = true;
		slider().dispatchEvent(new Event("input", { bubbles: true }));
		k.mute = false;
		holdSpeaker();
	}
	if (result.set) send("audio", "set", setFields(result.set));
}

// While the PC follows the slider the speaker's gain stays at 1 (SITE-123); the page's own slider handler has run first.
function holdSpeaker() {
	setTimeout(() => card() && slider() && card().setVolume(speakerVolume(k.step.on, Number(slider().value))), 0);
}

function codecMaster() {
	const codec = card() && card().codec && card().codec();
	return codec ? codec.master.raw : null;
}

// The guest's own volume control, read from the card's registers while Keep in step is on.
function stepTick() {
	const word = codecMaster();
	if (word === null || word === k.lastCodec) return;
	k.lastCodec = word;
	applyStep(codecWrite(k.step, word, performance.now()));
}

function onSlider() {
	if (!k || k.mute) return;
	applyStep(sliderMoved(k.step, Number(slider().value), performance.now()));
	if (k.step.on) holdSpeaker();
	k.lastHost = null;
	draw();
}

function setStep(on) {
	applyStep(on ? switchedOn(k.step, Number(slider().value), performance.now()) : switchedOff(k.step));
	if (on && k.stepTimer === null) k.stepTimer = setInterval(stepTick, 250);
	if (!on && k.stepTimer !== null) (clearInterval(k.stepTimer), (k.stepTimer = null));
	holdSpeaker();
	draw();
}

function startTest() {
	if (!card() || !peer("audio", "audio-play")) return;
	const before = card().stats().counters.dmaFrames;
	k.test = { before, last: before, stable: performance.now(), started: performance.now(), played: null, timer: setInterval(watchTest, 250) };
	setNote("test", T.testing);
	send("audio", "play", playFields("test"));
}

function endTest(text) {
	if (!k.test) return;
	clearInterval(k.test.timer);
	k.test = null;
	setNote("test", text);
}

// The tone's frames at the card, until the count has stood still for 1.5 s.
function watchTest() {
	const test = k && k.test;
	if (!test || !card()) return;
	const now = performance.now();
	const frames = card().stats().counters.dmaFrames;
	if (frames !== test.last) ((test.last = frames), (test.stable = now));
	if ((test.played && now - test.stable > 1500) || now - test.started > 40000) {
		const total = frames - test.before;
		endTest(total > 0 ? fill(T.testCounted, { n: total.toLocaleString("en-CA") }) : T.testSilent);
	}
}

// `audio host`: the page's output, microphone and volume, sent when they change.
function sendHost() {
	if (!peer("audio") || !card()) return;
	const s = card().stats();
	const host = { output: hostOutput(card().outputState(), s.muted), mic: hostMic(s.mic), volume: Math.round(slider() ? Number(slider().value) : s.volume * 100) };
	const text = JSON.stringify(host);
	if (text !== k.lastHost) {
		k.lastHost = text;
		send("audio", "host", hostFields(host));
	}
}

// `audio stats`, twice a second at most, only while the guest's sound card window is open (15 s after its last `open`). The PC's window says "Waiting
// for the page" when none has come for 3 s, so the message never waits on the output: the underrun count is the last one read, and the read (which the
// output answers from its own thread, and not at all while its context is suspended) is asked for again only when the last one is done or has timed out.
const SINK_WAIT_MS = 400;
function watchTick() {
	const w = k.watch;
	const now = performance.now();
	if (now - w.at > 15000 || !peer("audio")) {
		w.open = false;
		clearInterval(w.timer);
		w.timer = null;
		return;
	}
	sendHost();
	const s = card() && card().stats();
	if (!s || now - w.last < STATS_MS) return;
	w.last = now;
	send("audio", "stats", statsFields({ frames: s.counters ? s.counters.dmaFrames : 0, underruns: k.underruns || 0, rate: s.guestRate }));
	if (k.sinkAsked) return;
	k.sinkAsked = true;
	const mine = k;
	const done = () => (mine.sinkAsked = false);
	const timeout = new Promise((resolve) => setTimeout(resolve, SINK_WAIT_MS, "late"));
	Promise.race([card().sinkStats(), timeout]).then((sink) => {
		if (sink === "late") return setTimeout(done, 5000); // the output is not answering: ask again in a while, not twice a second
		if (sink) mine.underruns = sink.underrunEvents;
		done();
	}, done);
}

// ---- the system and the log: asked only while the panel is open ----

function onToggle() {
	if (!k) return;
	const open = diagOpen();
	if (open && peer("sys")) {
		k.log.open();
		k.poll.open();
	} else {
		k.poll.close();
		k.log.close();
		k.sys = null;
	}
	draw();
}

const askSys = () => k && diagOpen() && peer("sys") && k.host.send(...SYS_GET);

// ---- power ----

// ReactOS in v86 accepts ExitWindowsEx, then waits for a byte on COM1: a harmless `ctl resume` goes every 2 s, up to 8 times. power.js reports the end.
function nudge(count) {
	if (count >= 8 || !k) return;
	k.undo.push(
		setTimeout(() => {
			if (!k || k.off) return;
			k.host.send("ctl", "resume", [["channel", "file"]]);
			nudge(count + 1);
		}, 2000),
	);
}

function shutDown() {
	askConfirm(false);
	if (!peer("power", "power-shutdown")) return;
	k.pending = { id: send(...powerRequest("shutdown")) };
	setNote("power", T.shutdownAsking, true);
	nudge(0);
}

// The confirmation takes the item's place in the panel; `focus` is whether it hands the keyboard on (not when the panel is simply closed).
function askConfirm(show, focus = true) {
	const { ui } = k;
	ui.confirm.hidden = !show;
	ui.shutdown.button.hidden = show;
	if (focus) (show ? ui.yes : ui.shutdown.button).focus();
}

// ---- the kit CD ----

async function insertCd() {
	const mine = k;
	mine.disc = "inserting";
	setNote("cd", T.inserting);
	draw();
	try {
		const response = await fetch(KIT_ISO);
		if (!response.ok) throw new Error(response.status + " " + response.statusText);
		await mine.emulator.set_cdrom({ buffer: await response.arrayBuffer() });
		if (k !== mine) return;
		mine.disc = "kit";
		setNote("cd", T.inserted);
		echo(T.insertedEcho);
	} catch (error) {
		if (k !== mine) return;
		mine.disc = "empty";
		setNote("cd", fill(T.insertFailed, { why: error.message }), true);
	}
	draw();
}

function ejectCd() {
	k.emulator.eject_cdrom();
	k.disc = "empty";
	setNote("cd", T.ejected, true);
	draw();
}

// ---- drawing ----

// A note under its control; `say` also puts it on the status line, because a panel that is closed is not read out.
function setNote(key, text, say = false) {
	if (!k) return;
	k.ui.note[key].textContent = text;
	k.ui.note[key].hidden = !text;
	if (say) echo(text);
}

function draw() {
	if (!k) return;
	const { ui } = k;
	const stats = k.host.stats();
	// The page's own line about the PC having muted its sound (kit.js shows and hides it): a button when the helper can set the volume, words otherwise.
	const set = peer("audio", "audio-set");
	const badge = $("[data-sound-badge]");
	if (badge) {
		badge.dataset.unmute = set ? "on" : "off";
		badge.setAttribute("role", set ? "button" : "status");
		badge.tabIndex = set ? 0 : -1;
	}
	// Power: greyed with the reason in the item's small print.
	const reason = shutdownReason({
		off: k.off,
		switchOn: !k.board || k.board.switches.power,
		state: stats.state,
		hasPeer: Boolean(stats.peer),
		canShutDown: peer("power", "power-shutdown"),
		waited: performance.now() - k.born,
	});
	ui.shutdown.button.disabled = Boolean(reason);
	ui.shutdown.small.textContent = reason || T.shutdownHint;
	if (reason && !ui.confirm.hidden) askConfirm(false, false);
	// The CD drive.
	ui.drive.textContent = driveText(k.disc);
	ui.driveDot.dataset.tone = k.disc === "kit" || k.disc === "other" ? "ok" : "";
	ui.insert.button.disabled = k.off || k.disc === "inserting";
	ui.insert.small.textContent = k.off ? T.off : T.insertHint;
	ui.eject.button.disabled = k.off || k.disc === "empty" || k.disc === "inserting";
	ui.eject.small.textContent = !k.off && (k.disc === "empty" || k.disc === "inserting") ? T.ejectEmpty : "";
	// The switches wait for the PC to say hello.
	const ready = stats.state === "ready";
	if (k.board) for (const group of GROUPS) ((ui.boxes[group.key].checked = k.board.switches[group.key]), (ui.boxes[group.key].disabled = !ready));
	const usable = Boolean(card() && slider() && set && k.pc.mixer && k.pc.mixer.lines > 0);
	ui.step.disabled = !usable;
	if (!usable && k.step.on) ((ui.step.checked = false), setStep(false));
	ui.note.step.textContent = usable ? "" : !set ? T.stepNoHelper : k.pc.mixer ? T.stepNoMixer : "";
	ui.note.step.hidden = !ui.note.step.textContent;
	ui.soundNote.textContent = k.step.on ? T.stepOn : "";
	ui.soundNote.hidden = !k.step.on;
	if (!diagOpen()) return;
	ui.pc.textContent = describePc(k.pc.devices, k.pc.mixer);
	ui.test.disabled = !(card() && peer("audio", "audio-play"));
	if (!k.test && ui.test.disabled) ui.note.test.textContent = T.testNeeds;
	ui.system.textContent = k.sys ? systemLines(k.sys).join("; ") : peer("sys") || !stats.peer ? T.waiting : T.noSys;
	ui.log.textContent = k.log.text(k.level) || T.noLog;
	ui.log.scrollTop = ui.log.scrollHeight;
}

function build() {
	const ui = k.ui;
	const btn = (text, cls = "button button--alt") => el("button", { type: "button", className: cls, textContent: text });
	const note = (props = {}) => el("span", { className: "kit-note", role: "status", ...props });
	const block = (props = {}) => el("p", { className: "qp-note", hidden: true, ...props });
	ui.note = { power: block({ role: "status" }), cd: block({ role: "status" }), step: block(), test: note() };
	ui.soundNote = block();

	// Power: Shut down the PC, with its confirmation in its place.
	ui.shutdown = item("power", T.shutdown, T.shutdownHint);
	ui.yes = btn(T.shutdownYes, "button");
	const no = btn(T.shutdownNo);
	ui.confirm = el("div", { className: "kit-confirm", role: "group", ariaLabel: T.shutdown, hidden: true }, el("p", { textContent: T.shutdownConfirm }), el("div", { className: "kit-confirm-actions" }, ui.yes, no));
	ui.undoSlots = [];
	const power = slot("power");
	power.replaceChildren(ui.shutdown.button, ui.confirm, ui.note.power);

	// The CD: the drive's line, then the two buttons, then what to do next. The panel's fallback line (no helper for the drive) steps aside.
	ui.driveDot = el("span", { className: "qp-dot", ariaHidden: "true" });
	ui.drive = el("span", { textContent: driveText(k.disc) });
	ui.insert = item("disc", T.insert, T.insertHint);
	ui.eject = item("eject", T.eject, "");
	const disc = slot("disc");
	const fallback = disc.querySelector(".qp-note");
	if (fallback) {
		fallback.hidden = true;
		ui.undoSlots.push(() => (fallback.hidden = false));
	}
	ui.driveLine = el("p", { className: "qp-state", role: "status" }, ui.driveDot, ui.drive);
	ui.driveBox = el("div", { className: "kit-disc" }, ui.driveLine, ui.insert.button, ui.eject.button, ui.note.cd);
	disc.prepend(ui.driveBox);
	ui.undoSlots.push(() => ui.driveBox.remove());

	// Settings: the four things the helper may do, then Keep in step; the Sound panel says when the PC follows the slider.
	ui.boxes = {};
	const switches = [];
	for (const group of GROUPS) {
		const box = (ui.boxes[group.key] = el("input", { type: "checkbox", role: "switch", checked: true, disabled: true }));
		switches.push(el("label", { className: "qp-switch kit-switch" }, T.groups[group.key], box));
		box.addEventListener("change", () => {
			k.host.setCaps(k.board.set(group.key, box.checked));
			if (group.key === "sys") onToggle();
			draw();
		});
	}
	slot("switches").replaceChildren(...switches, el("p", { className: "qp-hint", textContent: T.switchesNote }));
	ui.step = el("input", { type: "checkbox", role: "switch", disabled: true });
	slot("step").replaceChildren(el("label", { className: "qp-switch kit-switch" }, T.step, ui.step), ui.note.step);
	slot("sound").replaceChildren(ui.soundNote);

	// The debug view: the PC's own rows and the test sound.
	ui.pc = el("dd");
	ui.system = el("dd");
	ui.log = el("pre", { className: "kit-log", tabIndex: 0 });
	const level = el("select", { ariaLabel: T.level });
	for (const [key, text] of Object.entries(T.levels)) level.add(new Option(text, key));
	const copy = btn(T.copy);
	const copied = note();
	ui.test = btn(T.test);
	ui.test.disabled = true;
	const rows = el("dl", { className: "diag-readout" }, el("dt", { textContent: T.pcSound }), ui.pc, el("dt", { textContent: T.system }), ui.system, el("dt", { textContent: T.log }), el("dd", {}, ui.log, level, copy, copied));
	ui.diag = $("[data-kit-diag]");
	ui.diag.replaceChildren(rows, el("p", {}, ui.test, ui.note.test));
	ui.diag.hidden = false;

	ui.yes.addEventListener("click", shutDown);
	no.addEventListener("click", () => askConfirm(false));
	ui.shutdown.button.addEventListener("click", () => askConfirm(true));
	ui.insert.button.addEventListener("click", insertCd);
	ui.eject.button.addEventListener("click", ejectCd);
	ui.step.addEventListener("change", () => setStep(ui.step.checked));
	ui.test.addEventListener("click", startTest);
	level.addEventListener("change", () => {
		k.level = level.value;
		send("log", "level", logLevelFields(level.value));
		draw();
	});
	copy.addEventListener("click", async () => {
		const text = k.log.text(k.level);
		try {
			await navigator.clipboard.writeText(text);
			copied.textContent = fill(T.copied, { n: text ? text.split("\n").length : 0 });
		} catch {
			copied.textContent = T.copyFailed;
		}
	});
	const onBadge = () => peer("audio", "audio-set") && send("audio", "set", setFields(unmuteRequest(card() && card().codec())));
	const badge = $("[data-sound-badge]");
	if (badge) {
		badge.addEventListener("click", onBadge);
		badge.addEventListener("keydown", (e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), onBadge()));
		ui.undoSlots.push(() => (badge.removeEventListener("click", onBadge), delete badge.dataset.unmute));
	}
	// A confirmation left open does not wait in a panel that was closed.
	const panel = power.closest('[role="dialog"]');
	if (panel && typeof MutationObserver === "function") {
		const watch = new MutationObserver(() => panel.hidden && !ui.confirm.hidden && askConfirm(false, false));
		watch.observe(panel, { attributes: true, attributeFilter: ["hidden"] });
		ui.undoSlots.push(() => watch.disconnect());
	}
}

// ---- attach and detach ----

/** Joins the glue to a machine: `host` is the link's handle. A second call replaces the first. */
export function attach(host, emulator) {
	detach();
	k = fresh(host, emulator);
	build();
	k.poll = createPoller(askSys, { setInterval: (...a) => setInterval(...a), clearInterval: (...a) => clearInterval(...a) });
	const diag = $("[data-diag]");
	diag.addEventListener("toggle", onToggle);
	// The debug view can be shown after the start ("Show the details" on the cover), which opens nothing by itself.
	const view = $("[data-debug]");
	if (view && typeof MutationObserver === "function") {
		const watch = new MutationObserver(onToggle);
		watch.observe(view, { attributes: true, attributeFilter: ["hidden"] });
		k.undo.push(() => watch.disconnect());
	}
	// Until the PC has said hello, "waiting" is the answer; after this long it is "no helper".
	k.undo.push(setTimeout(draw, HELLO_WAIT_MS + 50));
	if (slider()) slider().addEventListener("input", onSlider);
	host.on("message", onMessage);
	// The panel can be open before the helper has said hello (the visitor opened Diagnostics, then pressed Start or Reset): the first look at it
	// found no `sys` to ask, so the System row and the log are started when the link comes up, and stopped when it goes back to waiting.
	k.undo.push(host.on("state", (state) => (state === "ready" || state === "waiting") && onToggle()));
	// The time goes out as soon as the helper has said hello, and again every 15 minutes while the link is up.
	k.undo.push(host.on("state", (state) => state === "ready" && sendTime()));
	const timeTimer = setInterval(sendTime, TIME_SET_MS);
	k.undo.push(() => clearInterval(timeTimer));
	document.addEventListener("visibilitychange", onVisible);
	k.undo.push(() => document.removeEventListener("visibilitychange", onVisible));
	emulator.add_listener("emulator-stopped", () => k && k.host === host && ((k.off = true), setNote("power", T.off), draw()));
	k.undo.push(() => diag.removeEventListener("toggle", onToggle));
	k.undo.push(() => slider() && slider().removeEventListener("input", onSlider));
	// The card is attached just after the link, so the page's list is made a tick later.
	queueMicrotask(() => {
		if (!k || k.host !== host) return;
		const base = host.link.caps.split(",").filter(Boolean);
		if (card() && !base.includes("audio")) base.push("audio", "audio-set", "audio-play");
		k.board = switchBoard(base);
		host.setCaps(k.board.tokens());
		onToggle();
	});
	if (window.tryReactos) window.tryReactos.kitLink = { state: () => k };
}

export function detach() {
	if (!k) return;
	for (const item of k.undo) typeof item === "function" ? item() : clearTimeout(item);
	if (k.poll) k.poll.close();
	if (k.stepTimer !== null) clearInterval(k.stepTimer);
	if (k.watch.timer !== null) clearInterval(k.watch.timer);
	if (k.test) clearInterval(k.test.timer);
	for (const undo of k.ui.undoSlots || []) undo();
	for (const name of ["power", "switches", "step", "sound"]) $("[data-kit-" + name + "]")?.replaceChildren();
	const diag = $("[data-kit-diag]");
	if (diag) ((diag.hidden = true), diag.replaceChildren());
	k = null;
	if (window.tryReactos) window.tryReactos.kitLink = null;
}
