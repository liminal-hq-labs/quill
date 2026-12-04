// A guest for the host link in the page: speaks the protocol over a fake emulator's serial port, so the page's own code (host-link.js, kit-link.js) runs
// against a guest that does what a check asks, with no machine to boot. It credits each packet the way the helper does and can stop doing so, never
// answer a paste, refuse one, offer a copy, and open the sound card window. It uses the vendored library's own codec to read and write frames.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

// Options: creditAfterBytes (stop crediting past this many bytes), ok (answer a complete paste with `ok`), refuse (answer it with `refused` and this reason),
// answerHello (answer the page's `hello` with the guest's own, as the helper does), caps, window.
window.makeFakeGuest = async function (libUrl, options = {}) {
	const lib = await import(libUrl);
	const { FrameParser, Mux, packetsOf, writeBody } = lib;
	const listeners = new Map();
	const enc = new TextEncoder();
	const guest = {
		opts: { window: 4352, caps: "clip,audio,audio-set,audio-play,power,power-shutdown,sys,log", creditAfterBytes: Infinity, ok: true, refuse: null, creditDelayMs: 0, ...options },
		taken: 0, got: [], sentCredits: 0, parts: {}, set: null, nextId: 0, commits: [],
		emulator: {
			add_listener(name, fn) { (listeners.get(name) || listeners.set(name, []).get(name)).push(fn); },
			remove_listener(name, fn) { const l = listeners.get(name) || []; const i = l.indexOf(fn); if (i >= 0) l.splice(i, 1); },
			serial_send_bytes(n, bytes) { guest.fromPage(bytes); },
			keyboard_send_scancodes(codes) { guest.keys = (guest.keys || []).concat(codes); },
			set_cdrom() { return Promise.resolve(); }, eject_cdrom() {},
		},
	};
	const parser = new FrameParser();
	const mux = new Mux(4198400);
	guest.emit = (bytes) => { for (const b of bytes) for (const fn of [...(listeners.get("serial0-output-byte") || [])]) fn(b); };
	guest.send = (channel, op, fields = [], data = new Uint8Array(0)) => { for (const p of packetsOf(channel, guest.nextId++, writeBody(op, fields, data))) guest.emit(p); };
	guest.hello = () => guest.send("ctl", "hello", [["proto", 1], ["role", "guest"], ["app", "FAKE/0.1"], ["caps", guest.opts.caps], ["mods", ""], ["window", guest.opts.window], ["max", 4198400]]);
	guest.fromPage = (bytes) => {
		guest.taken += bytes.length;
		for (const ev of parser.push(bytes)) {
			if (ev.kind !== "packet") continue;
			const out = mux.push(ev.channel, ev.id, ev.more, ev.payload);
			if (out && out.message) guest.onMessage(out.message);
			if (!ev.more || true) guest.maybeCredit();
		}
	};
	guest.maybeCredit = () => {
		if (guest.totalCredited + guest.taken > guest.opts.creditAfterBytes) return;
		const n = guest.taken; guest.taken = 0;
		guest.totalCredited = (guest.totalCredited || 0) + n;
		const send = () => guest.send("ctl", "credit", [["n", n]]);
		guest.opts.creditDelayMs ? setTimeout(send, guest.opts.creditDelayMs) : send();
	};
	guest.onMessage = (m) => {
		guest.got.push({ channel: m.channel, op: m.op, fields: m.fields, size: m.data ? m.data.length : 0 });
		if (m.channel === "ctl" && m.op === "hello") { if (guest.opts.answerHello !== false) setTimeout(() => guest.hello(), 0); if (!guest.helloed) { guest.helloed = true; } guest.pageHello = m.fields; }
		if (m.channel === "clip" && m.op === "set") { guest.set = { seq: m.fields.find((f) => f[0] === "seq")[1], want: m.fields.find((f) => f[0] === "formats")[1].split(","), have: {} }; }
		if (m.channel === "clip" && m.op === "part" && guest.set) {
			const fmt = m.fields.find((f) => f[0] === "fmt")[1];
			guest.set.have[fmt] = m.data;
			if (guest.set.want.every((f) => guest.set.have[f])) {
				const seq = guest.set.seq; const done = guest.set; guest.set = null;
				if (guest.opts.ok) { guest.commits.push(Object.fromEntries(Object.entries(done.have).map(([k, v]) => [k, new TextDecoder().decode(v).slice(0, 40) + "|" + v.length]))); guest.send("clip", "ok", [["seq", seq]]); }
				else if (guest.opts.refuse) guest.send("clip", "refused", [["seq", seq], ["reason", guest.opts.refuse]]);
			}
		}
	};
	// A copy in the PC: the offer, then the text with it (the helper sends text up to 256 KiB at once).
	guest.offerText = (text, seq = (guest.offerSeq = (guest.offerSeq || 0) + 1)) => {
		const bytes = enc.encode(text);
		guest.send("clip", "offer", [["seq", seq], ["source", "user"], ["text", bytes.length]]);
		guest.send("clip", "data", [["seq", seq], ["fmt", "text"]], bytes);
	};
	return guest;
};
