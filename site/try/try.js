// The Try Quill page: starts the js-dos player on the FreeDOS disk when the visitor asks, and not before. The page works without it.
//
// Cache busting (SITE-4): the page asks try-manifest.json which bundle is current (never from a cache), loads that content-hashed
// bundle, gives js-dos a storage folder named after the hash, and deletes the folders of every other build. See docs/decisions.md.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

(function () {
	"use strict";

	var player = document.querySelector("[data-player]");
	if (!player) return;
	var startButton = player.querySelector("[data-start]");
	var startLabel = player.querySelector("[data-start-label]");
	var powerMenu = player.querySelector("[data-power-menu]");
	var restartButton = player.querySelector("[data-restart]");
	var stopButton = player.querySelector("[data-stop]");
	var displayMenu = player.querySelector("[data-display-menu]");
	var keysToggle = player.querySelector("[data-keys-toggle]");
	var fullButton = player.querySelector("[data-fullscreen]");
	var status = player.querySelector("#player-status");
	var stage = player.querySelector("[data-stage]");
	var host = player.querySelector("[data-dos]");
	var keysBar = player.querySelector("[data-keybar]");
	var modes = player.querySelectorAll("input[name=mode]");
	var shell = window.QuillPlayer || null;
	var drawer = shell ? shell.drawer(document.querySelector(".qp-drawer")) : null;
	var toolbar = shell ? shell.toolbar(player, { drawer: drawer }) : null;
	var cover = shell ? shell.cover(player.querySelector("[data-stage]")) : null;
	var statusLine = shell ? shell.status(player.querySelector("#player-status")) : null;
	// Tips (SITE-135): one at a time once Quill runs, in this order; the wheel tip is for a mouse, the drag tip for a finger.
	var coarse = typeof window.matchMedia === "function" && window.matchMedia("(pointer: coarse)").matches;
	var tips = shell ? shell.tips(player.querySelector(".qp-tip"), [
		"Select the screen to type. `F10` opens the menus.",
		coarse ? "Drag to move Quill's pointer and tap to click. The keys row stands in for a keyboard." : "The wheel over the screen scrolls the document, not the page.",
		"Display changes between 256 colours, 16 colours and text. It starts Quill again."
	], "quill-try-tips") : null;
	// Privacy is open on the first visit only.
	try {
		if (localStorage.getItem("quill-try-seen")) document.querySelector(".about details[open]").open = false;
		else localStorage.setItem("quill-try-seen", "1");
	} catch (e) {}
	var SPEED_NOTE = "Speed applies in Capture and on touch.";
	var speedRow = document.querySelector("[data-speed]");
	var speedInput = document.querySelector("[data-speed-input]");
	var mouseHint = player.querySelector("[data-mouse-hint]");
	var mouseMode = document.querySelector("[data-mouse-mode]");
	var mouseRadios = document.querySelectorAll("input[name=mouse]");
	var mouseNote = document.querySelector("[data-mouse-note]");
	var diagView = document.querySelector("[data-diag]");
	var pointerDebug = document.querySelector("[data-pointer-debug]");
	var traceButton = document.querySelector("[data-trace]");
	var coverError = player.querySelector("[data-cover-error]");
	var buildLine = document.querySelector("[data-build]");
	var freshLink = document.querySelector("[data-fresh]");

	var PREFIX = "js-dos/emulators/";
	// FreeDOS's start-up menu (scripts/try-disk/FDCONFIG.SYS) has one entry per mode, chosen by its digit key (js-dos key codes).
	var MODE_KEYS = { gfx: 49, g16: 50, text: 51 };
	var MODE_NAMES = { gfx: "graphics, 256 colours", g16: "graphics, 16 colours", text: "text mode" };
	// js-dos key codes for the on-screen keys.
	var KEYS = { esc: 256, enter: 257, tab: 258, up: 265, down: 264, left: 263, right: 262, pgup: 266, pgdn: 267, ctrl: 341, f10: 299, f7: 296 };
	var STORE = "quill-try-";
	// A key pressed before FreeDOS shows its menu waits in the keyboard buffer, so the delay only keeps the press from landing on the boot messages.
	var MENU_DELAY_MS = 1000;

	var manifest = null;
	var manifestReady = null;
	var running = null;
	var loading = null;
	var ci = null;
	var menuTimer = 0;

	function say(text) {
		if (statusLine) statusLine.say(text);
		else status.textContent = text;
	}

	function showCover(name, text) {
		if (cover) cover.show(name);
		if (cover && name === "loading" && text) cover.progress(null, text);
	}

	function canRun() {
		try {
			return typeof WebAssembly === "object" && typeof WebAssembly.instantiate === "function";
		} catch (e) {
			return false;
		}
	}

	function currentMode() {
		for (var i = 0; i < modes.length; i++) if (modes[i].checked) return modes[i].value;
		return "gfx";
	}

	try {
		var remembered = window.localStorage.getItem("quill-try-mode");
		if (remembered && MODE_KEYS[remembered]) {
			for (var i = 0; i < modes.length; i++) modes[i].checked = modes[i].value === remembered;
		}
	} catch (e) {
		// Storage is blocked (a private window): the default mode stays.
	}

	// The manifest says which bundle is current. It is asked for with no-store and a unique query, so neither the browser's cache nor a
	// shared one can answer with an older build.
	function loadManifest() {
		return fetch("try-manifest.json?t=" + Date.now(), { cache: "no-store" })
			.then(function (r) {
				if (!r.ok) throw new Error("The build manifest is missing (" + r.status + ").");
				return r.json();
			})
			.then(function (m) {
				if (!m || !/^quill\.[0-9a-f]{12}\.jsdos$/.test(m.bundle || "")) throw new Error("The build manifest is not valid.");
				manifest = m;
				return m;
			});
	}

	function hashOf(m) {
		return m.bundle.slice(6, 18);
	}

	function showBuild(m) {
		if (!buildLine) return;
		var day = (m.built || "").slice(0, 10);
		buildLine.textContent = "Build: " + hashOf(m) + (day ? " " + day : "");
		buildLine.title = "sha-256 " + m.sha256 + ", " + m.size + " bytes, built " + m.built;
	}

	// js-dos 8 keeps the bundles it has fetched in the browser's origin-private file system, in a folder it is told to use (the
	// opfsRoot option), under a name made from the bundle's address. The folder here is named after the bundle's hash, so a new build
	// starts empty and cannot find an old copy; folders of other builds, and js-dos's own default one (an earlier version of this
	// page used it), are deleted. Without the file system (an insecure address, a private window) there is nothing to clear.
	function clearCaches(keep) {
		var storage = navigator.storage;
		if (!storage || typeof storage.getDirectory !== "function") return Promise.resolve(0);
		return storage
			.getDirectory()
			.then(function (root) {
				var names = [];
				var walk = typeof root.keys === "function" ? root.keys() : null;
				if (!walk) return 0;
				var next = function () {
					return walk.next().then(function (step) {
						if (step.done) return null;
						names.push(step.value);
						return next();
					});
				};
				return next().then(function () {
					var stale = names.filter(function (n) {
						return n === "jsdos" || (n.indexOf(STORE) === 0 && n !== keep);
					});
					return Promise.all(
						stale.map(function (n) {
							return root.removeEntry(n, { recursive: true }).catch(function () {});
						}),
					).then(function () {
						return stale.length;
					});
				});
			})
			.catch(function () {
				return 0;
			});
	}

	function forceFresh(event) {
		event.preventDefault();
		say("Clearing the saved copy…");
		var urls = ["try-manifest.json", "try.js", "js-dos/js-dos.js", "js-dos/js-dos.css"];
		if (manifest) urls.push(manifest.bundle);
		// Replace whatever the browser's own cache holds for the files, then clear js-dos's, then load the page again.
		var refetch = urls.map(function (u) {
			return fetch(u + (u === "try-manifest.json" ? "?t=" + Date.now() : ""), { cache: "reload" }).catch(function () {});
		});
		Promise.all(refetch)
			.then(function () {
				return clearCaches("");
			})
			.then(function () {
				window.location.reload();
			});
	}

	if (freshLink) freshLink.addEventListener("click", forceFresh);

	var manifestFailed = false;
	function readManifest() {
		manifestFailed = false;
		manifestReady = loadManifest().then(
			function (m) {
				showBuild(m);
				clearCaches(STORE + hashOf(m));
				return m;
			},
			function (error) {
				manifestFailed = true;
				if (buildLine) buildLine.textContent = "Build: not available";
				throw error;
			},
		);
		manifestReady.catch(function () {});
	}
	readManifest();

	if (!canRun()) {
		document.getElementById("nowasm").hidden = false;
		startButton.disabled = true;
		displayMenu.disabled = true;
		player.setAttribute("data-power", "error");
		showCover("nowasm");
		say("This browser can't run the player.");
		return;
	}

	// The player's style sheet and script are fetched on the first start, with the version the manifest names. Both come from this site.
	function load(m) {
		if (loading) return loading;
		var v = "?v=" + m.assets["js-dos.js"];
		loading = new Promise(function (resolve, reject) {
			var css = document.createElement("link");
			css.rel = "stylesheet";
			css.href = "js-dos/js-dos.css?v=" + m.assets["js-dos.css"];
			// The player's sheet carries a reset (Tailwind's preflight) that styles the whole document: links lose their colour and underline, headings their size.
			// Placed before the page's own sheets, the page's rules win where the two meet, and the reset still applies inside the player.
			var first = document.head.querySelector('link[rel="stylesheet"]');
			document.head.insertBefore(css, first);
			var script = document.createElement("script");
			script.src = "js-dos/js-dos.js" + v;
			script.onload = function () {
				if (typeof window.Dos === "function") resolve(window.Dos);
				else reject(new Error("The player did not load."));
			};
			script.onerror = function () {
				reject(new Error("The player could not be fetched."));
			};
			document.head.appendChild(script);
		});
		loading.catch(function () {
			loading = null;
		});
		return loading;
	}

	// The pointer is the page's own (SITE-22): js-dos's mouse capture is off and the stage stops its mouse, pointer and touch events, so
	// js-dos sees none of them. site/js/pointer.js follows the visitor's pointer (or captures it, or acts as a trackpad for a finger) and
	// gives this adapter whole counts of relative motion, once an animation frame.
	//
	// The units are CuteMouse's, measured (docs/plans/pointer.md, "js-dos units"). The disk's driver is started with /R13 and its speed-up
	// is switched off by scripts/patch-ctmouse.py, so it is linear: one count moves the pointer 111/256 of a pixel across and 193/256 of a pixel
	// down (0.4336 and 0.7539; the driver keeps the fraction), whatever the speed. The guest's pointer range is 640 by 480 in both graphics modes; in text mode it is a virtual 640 by 200,
	// shown over the whole 4 by 3 screen, so the module is given a 640 by 480 picture and the vertical units are scaled by 200/480.
	var COUNTS_PER_PIXEL = { x: 256 / 111, y: 256 / 193 };
	var TEXT_RANGE_HEIGHT = 200;
	var PICTURE = { w: 640, h: 480 };

	var pointer = null;
	var query = new URLSearchParams(window.location.search);
	// ?debug=1 shows the builder's view (the bridge line, the pointer line and the trace button); ?pointer=debug shows the last two, as before.
	var debugView = query.get("debug") === "1";
	var debugPointer = debugView || query.get("pointer") === "debug";
	if (debugPointer && diagView) diagView.hidden = false;
	var debugTimer = 0;
	var frameSizeAt = "";

	function pointerUnits(mode) {
		return { x: COUNTS_PER_PIXEL.x, y: (COUNTS_PER_PIXEL.y * (mode === "text" ? TEXT_RANGE_HEIGHT : PICTURE.h)) / PICTURE.h };
	}

	// ?mouse=follow or capture (or the old lock) and ?speed=N set the pointer for this visit; without them the stored choice, or Follow,
	// is used.
	function pointerDefaults() {
		var asked = query.get("mouse");
		var mode = asked === "lock" ? "capture" : asked === "follow" || asked === "capture" ? asked : "auto";
		var speed = Number(query.get("speed"));
		return { mode: mode, speed: speed > 0 ? speed : 1, force: mode !== "auto" || speed > 0 };
	}

	// Says whether the browser has the pointer, on a screen that can lock it (a touch screen cannot, and has its own gestures).
	var touchOnly = typeof window.matchMedia === "function" && window.matchMedia("(pointer: coarse)").matches;

	function hint(state) {
		mouseHint.textContent = "";
		if (!ci || !state) return;
		if (touchOnly || state.pointerType === "touch") {
			mouseHint.textContent = "Drag a finger to move Quill's pointer, tap to click, tap with two fingers to right-click.";
		} else if (state.mode === "capture") {
			mouseHint.textContent = state.captured
				? "The mouse is captured. Press Esc to get your pointer back."
				: "Click the screen to capture the mouse, so Quill's pointer follows yours.";
			if (state.wholeOnly) {
				mouseHint.appendChild(document.createTextNode(" This browser reports captured moves in whole pixels, which can lose diagonals. Follow is smoother here. "));
				var useFollow = document.createElement("button");
				useFollow.type = "button";
				useFollow.className = "button button--alt";
				useFollow.textContent = "Use Follow";
				useFollow.addEventListener("click", function () {
					if (pointer) pointer.setMode("follow");
				});
				mouseHint.appendChild(useFollow);
			}
		} else {
			mouseHint.textContent = "In Follow, Quill's pointer stays under yours.";
		}
	}

	function renderPointer(state) {
		for (var i = 0; i < mouseRadios.length; i++) mouseRadios[i].checked = mouseRadios[i].value === state.mode;
		mouseMode.hidden = touchOnly;
		// The slider acts only where counts are scaled by it: Capture, and a finger. In Follow the guest's pointer is under yours.
		speedRow.hidden = !(state.mode === "capture" || touchOnly || state.pointerType === "touch");
		if (Number(speedInput.value) !== state.speed) speedInput.value = String(state.speed);
		mouseNote.textContent = SPEED_NOTE;
		hint(state);
	}

	function pointerLine() {
		if (!pointer) return;
		var s = pointer.state();
		pointerDebug.textContent =
			"Pointer: " + s.mode + (s.captured ? " (captured)" : "") + ", raw " + s.raw + ", secure " + (s.secure ? "yes" : "no") + ", coalesced " + (s.coalesced ? "yes" : "no") +
			", fractional " + Math.round(s.fractionalShare * 100) + " %, whole-only " + (s.wholeOnly ? "yes" : "no") + ", dpr " + s.dpr + ", calls a frame " + s.packetsPerFrame +
			", units " + pointerUnitsText + ", model " + (s.model ? Math.round(s.model[0]) + "," + Math.round(s.model[1]) : "none");
	}
	var pointerUnitsText = "";

	function saveTrace() {
		if (!pointer) return;
		var trace = pointer.trace.stop();
		trace.page = "try";
		trace.display = currentRunMode;
		var link = document.createElement("a");
		link.href = URL.createObjectURL(new Blob([JSON.stringify(trace)], { type: "application/json" }));
		link.download = "quill-try-pointer-trace.json";
		document.body.appendChild(link);
		link.click();
		link.remove();
		window.setTimeout(function () {
			URL.revokeObjectURL(link.href);
		}, 1000);
		pointer.trace.start();
	}

	var currentRunMode = "gfx";

	// DOSBox joins the calls that arrive in one tick of its clock (about 25 ms; measured) into one report for the mouse, and a report holds
	// 255 counts an axis, so more wraps round (one call of 300 counts moves the pointer as 44 do). A call that clamps the guest pointer at an
	// edge (a park, or the overshoot on reaching an edge) also needs its own report: joined with the call after it, the two would cancel before
	// the guest clamped. So calls go out in windows of 30 ms that hold at most 80 counts an axis between them (three windows can share a tick
	// when the emulator stalls: 240 is under 255), and a window that has had a clamping call is closed to the calls after it.
	var PACE_WINDOW_MS = 30;
	var PACE_COUNTS = 80;
	var paceQueue = [];
	var paceTimer = 0;
	var paceFrom = -1e9;
	var paceX = 0;
	var paceY = 0;
	var paceClosed = false;

	function paceRun() {
		paceTimer = 0;
		while (paceQueue.length && ci) {
			var job = paceQueue[0];
			var now = window.performance.now();
			var fresh = now - paceFrom >= PACE_WINDOW_MS;
			var room = job.run || (Math.abs(paceX + job.dx) <= PACE_COUNTS && Math.abs(paceY + job.dy) <= PACE_COUNTS);
			if (!fresh && (paceClosed || !room)) {
				paceTimer = window.setTimeout(paceRun, paceFrom + PACE_WINDOW_MS - now + 1);
				return;
			}
			if (fresh) {
				paceFrom = now;
				paceX = 0;
				paceY = 0;
				paceClosed = false;
			}
			paceQueue.shift();
			if (job.run) job.run();
			else {
				ci.sendMouseRelativeMotion(job.dx, job.dy);
				paceX += job.dx;
				paceY += job.dy;
				if (job.clamps) paceClosed = true;
			}
		}
	}

	function pace(job) {
		paceQueue.push(job);
		if (!paceTimer) paceRun();
	}

	// What is left (a button release from detaching) goes at once, and the rest is dropped: the player is being replaced.
	function paceFlush() {
		window.clearTimeout(paceTimer);
		paceTimer = 0;
		if (ci)
			paceQueue.forEach(function (job) {
				if (job.run) job.run();
			});
		paceQueue = [];
		paceFrom = -1e9;
		paceClosed = false;
	}

	// The wheel (SITE-110). js-dos 8.5.3 cannot send a wheel to DOSBox (its wasm exports mouseMove, mouseButton and mouseSync, nothing else),
	// so the page turns it into keys. The module counts notches (one per WHEEL_PIXELS, so one Firefox click of three lines is one notch and a
	// touchpad's small deltas add up). A notch is one Ctrl+Page Down (down) or Ctrl+Page Up (up): DOS Quill scrolls the view three lines, the
	// caret staying where it is (SITE-113; the program's side is the pull request that adds the keys, so the page must not ship before it).
	// Notches owed are one signed number paid one key every WHEEL_KEY_MS and never more than WHEEL_OWED_MAX; a turn the other way drops
	// what was owed. The pace is the guest's: measured, DOS Quill takes keys at about one in 40 ms (30 Right presses sent every 16 ms made 20
	// moves, every 40 ms 28, every 50 ms 29 and every 60 ms all 30), the rest lost from the BIOS buffer.
	var WHEEL_PIXELS = 48;
	var WHEEL_KEY_MS = 70;
	var WHEEL_OWED_MAX = 20;
	var wheelOwed = 0;
	var wheelTimer = 0;

	function wheelSend() {
		wheelTimer = 0;
		if (!ci || !wheelOwed) {
			wheelOwed = 0;
			return;
		}
		// Ctrl is held, the page key pressed and let go, and Ctrl let go, by the one call (as the Ctrl+Alt+Del of js-dos's own bar does).
		ci.simulateKeyPress(KEYS.ctrl, wheelOwed > 0 ? KEYS.pgdn : KEYS.pgup);
		wheelOwed += wheelOwed > 0 ? -1 : 1;
		if (wheelOwed) wheelTimer = window.setTimeout(wheelSend, WHEEL_KEY_MS);
	}

	function wheelTurn(notches) {
		wheelOwed = (wheelOwed > 0) === (notches > 0) ? wheelOwed + notches : notches;
		wheelOwed = Math.max(-WHEEL_OWED_MAX, Math.min(WHEEL_OWED_MAX, wheelOwed));
		if (!wheelTimer) wheelSend();
	}

	function wheelStop() {
		window.clearTimeout(wheelTimer);
		wheelTimer = 0;
		wheelOwed = 0;
	}

	function attachPointer(mode) {
		detachPointer();
		if (!window.QuillPointer) return;
		var units = pointerUnits(mode);
		pointerUnitsText = units.x.toFixed(3) + " by " + units.y.toFixed(3);
		var down = { left: false, right: false };
		pointer = window.QuillPointer.attach({
			stage: stage,
			picture: function () {
				return { el: host.querySelector("canvas") || host, w: PICTURE.w, h: PICTURE.h };
			},
			units: units,
			send: {
				move: function (dx, dy, clamps) {
					pace({ dx: dx, dy: dy, clamps: clamps });
				},
				// js-dos has a left and a right button; the middle one is dropped.
				buttons: function (left, middle, right) {
					pace({
						run: function () {
							if (left !== down.left) ci.sendMouseButton(0, (down.left = left));
							if (right !== down.right) ci.sendMouseButton(1, (down.right = right));
						},
					});
				},
				wheel: wheelTurn,
			},
			// The wheel works as soon as the pointer is over the screen (the page does not scroll under it), and Ctrl+wheel stays the browser's.
			wheelOverPicture: true,
			wheelPixelsPerNotch: WHEEL_PIXELS,
			maxCount: PACE_COUNTS,
			// The units are exact (the driver is linear) and every count is sent, so the model stays true between visits to the screen. Where the
			// guest's pointer is comes from Quill's start (the display changes and Quill centres it: watchFrameSize), and from the edges.
			parkOnEnter: false,
			defaults: pointerDefaults(),
			storageKey: "quill-try-pointer",
			stopEvents: true,
			onState: renderPointer,
			// The press that selects the screen gives the emulated PC the keyboard.
			onSelect: function () {
				stage.focus({ preventScroll: true });
			},
		});
		if (debugPointer) {
			pointerDebug.hidden = false;
			traceButton.hidden = false;
			pointer.trace.start();
			window.clearInterval(debugTimer);
			debugTimer = window.setInterval(pointerLine, 500);
		}
	}

	function detachPointer() {
		window.clearInterval(debugTimer);
		pointerDebug.hidden = true;
		traceButton.hidden = true;
		if (pointer) pointer.detach();
		pointer = null;
		wheelStop();
		paceFlush();
		mouseHint.textContent = "";
	}

	// A change of the guest's display (Quill starting, after FreeDOS's menu or the prompt) is Quill putting its pointer in the middle of its
	// screen: the middle of 640 by 480 in graphics, and in text mode the middle cell of the 80 by 25 (column 40, row 12) of eight virtual
	// pixels each, in the 640 by 480 the module is given.
	function watchFrameSize() {
		if (!ci || typeof ci.events !== "function") return;
		ci.events().onFrameSize(function (width, height) {
			var key = width + "x" + height;
			if (key === frameSizeAt) return;
			frameSizeAt = key;
			if (pointer) pointer.assume(PICTURE.w / 2, currentRunMode === "text" ? (12 * 8 * PICTURE.h) / TEXT_RANGE_HEIGHT : PICTURE.h / 2);
		});
	}

	// state is the page's (idle, loading, running); failed marks an idle page after a start that did not work.
	var touchKeys = true;
	function show(state, failed) {
		var running = state === "running";
		player.setAttribute("data-state", state);
		player.setAttribute("data-power", failed ? "error" : state);
		startButton.hidden = running;
		startButton.disabled = state !== "idle";
		startLabel.textContent = failed ? "Try again" : state === "loading" ? "Starting…" : "Start";
		powerMenu.hidden = !running;
		if (tips) tips.setActive(running);
		displayMenu.disabled = state === "loading";
		fullButton.hidden = !running;
		// The keys row is for a touch screen, which has no keyboard for the PC; Keys hides it.
		keysToggle.hidden = !(running && touchOnly);
		keysBar.hidden = !(running && touchOnly && touchKeys);
		for (var i = 0; i < modes.length; i++) modes[i].disabled = state === "loading";
		for (var j = 0; j < mouseRadios.length; j++) mouseRadios[j].disabled = !running;
		speedInput.disabled = !running;
		if (!running) {
			speedRow.hidden = true;
			mouseNote.textContent = SPEED_NOTE + " The mouse choices work once Quill is running.";
		}
		showCover(running ? "" : state === "loading" ? "loading" : failed ? "error" : "idle", "Loading the player…");
	}

	// Picks the FreeDOS menu entry for the chosen mode. The menu is on screen when the emulator is ready and waits there for a key.
	function chooseMode(mode) {
		window.clearTimeout(menuTimer);
		menuTimer = window.setTimeout(function () {
			if (ci) ci.simulateKeyPress(MODE_KEYS[mode]);
		}, MENU_DELAY_MS);
	}

	function start() {
		var mode = currentMode();
		try {
			window.localStorage.setItem("quill-try-mode", mode);
		} catch (e) {
			// Not remembered.
		}
		say("Loading the player…");
		show("loading");
		if (manifestFailed) readManifest();
		manifestReady
			.then(function (m) {
				return load(m).then(function (Dos) {
					say("Starting FreeDOS…");
					showCover("loading", "Starting FreeDOS…");
					ci = null;
					running = Dos(host, {
						// The bundle's name holds its hash, and so does the storage folder: one build never sees another's copy.
						url: m.bundle,
						opfsRoot: STORE + hashOf(m),
						fsChanges: { local: false },
						pathPrefix: PREFIX,
						pathSuffix: "?v=" + m.assets.emulators,
						backend: "dosbox",
						mouseCapture: false,
						autoStart: true,
						kiosk: true,
						noCloud: true,
						noNetworking: true,
						renderAspect: "4/3",
						imageRendering: "pixelated",
						theme: "dark",
						onEvent: function (event, arg) {
							if (event === "emu-ready") say("Starting FreeDOS…");
							if (event === "ci-ready") {
								ci = arg;
								if (window.quillBridge) window.quillBridge.attach(arg);
								currentRunMode = mode;
								// js-dos never captures the mouse or reads the stage's pointer: the page's pointer module does both.
								if (running && typeof running.setMouseCapture === "function") running.setMouseCapture(false);
								attachPointer(mode);
								watchFrameSize();
								chooseMode(mode);
								show("running");
								// Start has hidden itself; a focus the page lost (a keyboard visitor pressed Enter on it) comes to the screen, so the next Tab goes on from there. A focus the visitor put elsewhere stays.
								if (!document.activeElement || document.activeElement === document.body) stage.focus({ preventScroll: true });
								say("Running in " + MODE_NAMES[mode] + ". Select the screen to type.");
							}
						},
					});
				});
			})
			.catch(function (error) {
				// The exact message stays in the console; the visitor gets a plain reason.
				if (window.console) console.error(error);
				var reason = /manifest/i.test(error.message) ? "the disk could not be fetched." : "the player did not load.";
				var sentence = "Quill could not start: " + reason + " Check your connection and try again.";
				stop();
				show("idle", true);
				if (coverError) coverError.textContent = sentence;
				say(sentence);
			});
	}

	function stop() {
		window.clearTimeout(menuTimer);
		if (running && typeof running.stop === "function") {
			try {
				running.stop();
			} catch (e) {
				// The player is already gone.
			}
		}
		detachPointer();
		running = null;
		ci = null;
		frameSizeAt = "";
		host.textContent = "";
	}

	// Restart boots the emulated PC again, in the mode chosen now; saved files are gone.
	function restart() {
		stop();
		start();
	}

	// js-dos listens for keys on the window. Keys pressed in the toolbar, its panels or the drawer are the visitor's, not the PC's: without
	// this, closing a panel with Esc would hand the PC the key's release.
	[player, document.querySelector(".qp-drawer")].forEach(function (area) {
		["keydown", "keyup", "keypress"].forEach(function (type) {
			area.addEventListener(type, function (event) {
				if (!stage.contains(event.target)) event.stopPropagation();
			});
		});
	});
	// The PC takes every key, Tab included, so a visitor with a keyboard only could not leave it. Shift+Esc moves the keyboard between the page and the PC:
	// on the screen it goes to the toolbar; anywhere else (outside a panel or the drawer) it goes to the screen.
	window.addEventListener(
		"keydown",
		function (event) {
			if (event.key !== "Escape" || !event.shiftKey || event.ctrlKey || event.altKey || event.metaKey || player.getAttribute("data-state") !== "running") return;
			var inStage = stage.contains(event.target);
			if (!inStage && event.target instanceof Element && event.target.closest('dialog, [role="dialog"], input, textarea, select')) return;
			event.preventDefault();
			event.stopImmediatePropagation();
			if (inStage) {
				var stop = player.querySelector('[role="toolbar"] button[tabindex="0"]') || player.querySelector('[role="toolbar"] button:not([hidden])');
				if (stop) stop.focus();
				say("The keyboard is back on the page. Shift+Esc gives it to the PC again.");
			} else {
				stage.focus({ preventScroll: true });
				say("The PC has the keyboard. Shift+Esc gives it back to the page.");
			}
		},
		true,
	);
	speedInput.addEventListener("input", function () {
		if (pointer) pointer.setSpeed(speedInput.value);
	});
	for (var m = 0; m < mouseRadios.length; m++) {
		mouseRadios[m].addEventListener("change", function (event) {
			if (pointer && event.target.checked) pointer.setMode(event.target.value);
		});
	}
	traceButton.addEventListener("click", saveTrace);
	startButton.addEventListener("click", start);
	Array.prototype.forEach.call(player.querySelectorAll("[data-start-cover]"), function (button) {
		button.addEventListener("click", start);
	});
	document.querySelector("[data-tips-show]").addEventListener("click", function () {
		if (tips) tips.show();
	});
	restartButton.addEventListener("click", function () {
		if (toolbar) toolbar.close(false);
		restart();
		stage.focus({ preventScroll: true });
	});
	// Stop turns the emulator off and goes back to the cover; Start runs it again.
	stopButton.addEventListener("click", function () {
		if (toolbar) toolbar.close(false);
		stop();
		show("idle");
		say("Stopped. What you typed is gone.");
		startButton.focus();
	});
	// A change of display while Quill runs starts it again. The wait lets the arrow keys pass over a choice on the way to another.
	var modeTimer = 0;
	for (var d = 0; d < modes.length; d++) {
		modes[d].addEventListener("change", function () {
			window.clearTimeout(modeTimer);
			if (player.getAttribute("data-state") !== "running" || currentMode() === currentRunMode) return;
			modeTimer = window.setTimeout(function () {
				if (player.getAttribute("data-state") !== "running" || currentMode() === currentRunMode) return;
				if (toolbar) toolbar.close(false);
				say("Starting Quill again in " + MODE_NAMES[currentMode()] + "…");
				restart();
			}, 600);
		});
	}
	keysToggle.addEventListener("click", function () {
		touchKeys = keysToggle.getAttribute("aria-pressed") !== "true";
		keysToggle.setAttribute("aria-pressed", String(touchKeys));
		keysBar.hidden = !(touchKeys && touchOnly && player.getAttribute("data-state") === "running");
	});
	fullButton.addEventListener("click", function () {
		var el = stage;
		var go = el.requestFullscreen || el.webkitRequestFullscreen;
		var refused = function () {
			say("This browser kept full screen for itself.");
		};
		if (!go) return refused();
		var asked = go.call(el);
		if (asked && typeof asked.catch === "function") asked.catch(refused);
	});
	keysBar.addEventListener("click", function (event) {
		var b = event.target.closest("[data-key]");
		if (!b || !ci) return;
		var names = b.getAttribute("data-key").split("+");
		ci.simulateKeyPress.apply(
			ci,
			names.map(function (n) {
				return KEYS[n];
			}),
		);
	});
	show("idle");
})();
