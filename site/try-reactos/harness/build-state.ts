// Boot the disk in headless Chromium, open Quill32 on the sample letter, let the disk go quiet and save the machine state.
// The page posts the raw state to the server, which stores it in the images folder as NAME.bin, and the sound card's registers as NAME.audio.json
// (SITE-53: the page adds the card on a cold boot, and the state is saved with the machine halted and no sound playing).
// Usage: node build-state.ts [--name state-q32] [--manual] [--zero] [--param k=v ...]
// --manual: launch Quill with the Run box from a CD (phase 1). Without it the image opens the demo letter itself, from its Run key.
// --zero: before saving, run the guest's RAM-zeroing step (see the README) so free memory compresses.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

import path from "node:path";
import { fileURLToPath } from "node:url";
import { KEY, PROFILES, BASE, grab, launch, pageUrl, save, sleep } from "./lib.ts";

const here = path.dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
const opt = (k: string, d: string) => (args.includes("--" + k) ? args[args.indexOf("--" + k) + 1] : d);
const name = opt("name", "state-q32");
const params: Record<string, string> = { disk: "/images/reactos16-trim.img", boot: "hd", ram: "256" };
args.forEach((a, i) => {
	if (a === "--param") {
		const eq = args[i + 1].indexOf("=");
		params[args[i + 1].slice(0, eq)] = args[i + 1].slice(eq + 1);
	}
});
params.statename = name;
const run = `${name}-${Date.now().toString(36)}`;
const s = await launch(run, PROFILES.unthrottled, false);
const ev = <T>(f: string): Promise<T> => s.page.evaluate(f) as Promise<T>;
const sendKey = (c: number[]) => s.page.evaluate((k) => { window.tryReactos.input.key(k); window.tryReactos.input.key(k.map((v: number) => v | 0x80)); }, c);
const quiet = async (secs: number) => {
	let last = await ev<number>("window.tryReactos.stats.ideReadBytes");
	let since = Date.now();
	while (Date.now() - since < secs * 1000) {
		await sleep(500);
		const n = await ev<number>("window.tryReactos.stats.ideReadBytes");
		if (n !== last) {
			last = n;
			since = Date.now();
		}
	}
};
// The desktop, then Quill with the demo letter: opened by the image itself, or with --manual from the Run box.
async function showQuill() {
	while (!(await ev<boolean>("window.__m.taskbarScore() > 0.3"))) await sleep(500);
	await quiet(8);
	await sleep(15000); // let the shell's start-up work finish
	if (!args.includes("--manual")) {
		const whiteExpr = "(() => { const c = window.tryReactos.canvas(); if (!c || !c.width) return false; const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 0; i < d.length; i += 16) if (d[i] > 250 && d[i+1] > 250 && d[i+2] > 250) n++; return n / (d.length / 16) > 0.3; })()";
		while (!(await ev<boolean>(whiteExpr))) await sleep(500);
		await sleep(5000);
		await quiet(10);
	} else {
		await runBox(opt("exe", "D:\\QUILL32.EXE D:\\DEMO.QLD"));
		await sleep(15000);
		await quiet(10);
	}
}

// The disk was installed on QEMU's hardware, and v86's is different (other PCI ids and subsystems), so this cold boot is the first that sees
// v86's AC'97 card: plug and play installs its driver 30 to 60 s after the desktop, when every program in the session (the host link helper, the
// shell, Quill) has already asked winmm for its devices and been told there are none. They never ask again, so a desktop saved now restores
// with "No sound card" in the PC however long it runs. Wait for the guest's own driver to start the card (it turns variable rate audio on,
// register 0x2A bit 0), let the install write its settings, then restart the guest: the second boot finds the card installed and every program
// starts with it. The restart's registry and driver writes stay in the emulator's disk, which the saved state carries.
async function restartForTheCard() {
	const driverStarted = "(() => { const h = window.tryReactos.soundHandle; return Boolean(h) && (h.getAc97State().nam[0x2a >> 1] & 1) === 1; })()";
	const since = Date.now();
	while (!(await ev<boolean>(driverStarted))) {
		if (Date.now() - since > 300000) throw new Error("the guest's driver did not start the sound card within 5 minutes of the desktop");
		await sleep(1000);
	}
	console.log("the guest's driver started the card", Math.round((Date.now() - since) / 1000), "s after Quill showed");
	await sleep(20000); // the rest of the install: the class settings, winmm's driver entry
	await quiet(10);
	await runBox("shutdown -r -t 0");
	const down = Date.now();
	while (await ev<boolean>("window.__m.taskbarScore() > 0.3")) {
		if (Date.now() - down > 180000) throw new Error("the guest did not restart within 3 minutes");
		await sleep(500);
	}
	console.log("the guest is restarting");
}

async function runBox(text: string) {
	await s.page.evaluate((c) => { const i = window.tryReactos.input; i.key(c[0]); i.key(c[1]); i.key(c[1].map((v: number) => v | 0x80)); i.key(c[0].map((v: number) => v | 0x80)); }, [KEY.win, KEY.r]);
	await sleep(2500);
	for (const ch of text) {
		await s.page.evaluate((x) => window.tryReactos.input.text(x), ch);
		await sleep(120);
	}
	await sleep(800);
	await sendKey(KEY.enter);
}

try {
	await s.page.goto(pageUrl(run, params));
	await s.page.click("[data-start]");
	await showQuill();
	await restartForTheCard();
	await showQuill();
	const guest = await ev<{ out: number; outname?: string } | null>("window.tryReactos.kitLink?.state()?.pc?.devices ?? null");
	if (!guest || !(guest.out > 0)) throw new Error("the guest has no sound card after the restart (" + JSON.stringify(guest) + "): a state saved now would say No sound card");
	console.log("the guest's sound card:", JSON.stringify(guest));
	if (args.includes("--zero")) {
		// Touch and release every free page (C:\ReactOS\MEMFILL.EXE), so stale data in free RAM becomes zeros and the state compresses.
		await runBox("C:\\ReactOS\\MEMFILL.EXE");
		await sleep(20000);
		await quiet(10);
	}
	// The sound card: present (the cold boot added it), driven by the guest's own driver, and idle, so that only its registers matter.
	if ((await ev<boolean>("Boolean(window.tryReactos.soundHandle)")) === false) throw new Error("the page did not add the sound card: the state would have none");
	const idleSince = Date.now();
	while (await ev<boolean>("window.tryReactos.soundHandle.stats().playing || window.tryReactos.soundHandle.stats().interrupt")) {
		if (Date.now() - idleSince > 60000) throw new Error("the sound card is still playing, or holding its interrupt, after a minute: a state saved now would resume a sound");
		await sleep(500);
	}
	const cardUsed = await ev<boolean>("window.tryReactos.soundHandle.stats().counters.bdlReads >= 0 && window.tryReactos.soundHandle.stats().registered");
	if (!cardUsed) throw new Error("the sound card was never registered");
	// COM1 quiet: a state saved with the serial port's interrupt pending, or bytes waiting in its queue, makes ReactOS's serial driver stop reading the
	// host link after a restore. Wait for the helper's traffic to end; after a while clear a stuck interrupt and lower the line (what uart-nudge.js does
	// after a restore), then insist on a clear port.
	const com1 = () => ev<{ ints: number; iir: number; input: number } | null>("(() => { const u = window.tryReactos.emulator.v86?.cpu?.devices?.uart0; return u ? { ints: u.ints, iir: u.iir, input: u.input.length } : null; })()");
	const quietSince = Date.now();
	let cleared = false;
	for (;;) {
		const u = await com1();
		if (!u) {
			console.log("com1: v86 has no uart0 here; nothing to check");
			break;
		}
		if (u.ints === 0 && u.iir === 1 && u.input === 0) {
			console.log("com1 quiet at save:", JSON.stringify(u));
			break;
		}
		if (Date.now() - quietSince > 20000 && !cleared) {
			console.log("com1 not quiet after 20 s, clearing the pending interrupt:", JSON.stringify(u));
			await s.page.evaluate("(() => { const cpu = window.tryReactos.emulator.v86.cpu; const u = cpu.devices.uart0; u.ints = 0; u.iir = 1; cpu.device_lower_irq(u.irq); })()");
			cleared = true;
		}
		if (Date.now() - quietSince > 60000) throw new Error("COM1 is not quiet after a minute (" + JSON.stringify(u) + "): a state saved now could carry a stuck receive interrupt");
		await sleep(250);
	}
	const f = await grab(s.page);
	if (f) save(path.join(here, "..", "out", name), "before-save.png", f.png);
	const t0 = Date.now();
	await s.cdp.send("Network.disable"); // the protocol would otherwise echo the whole state as a request body
	const info = await s.page.evaluate(async (base) => {
		// The page lets the card go when the machine stops, so take hold of its handle first; its registers stay readable.
		const card = window.tryReactos.soundHandle;
		await window.tryReactos.emulator.stop();
		const t = performance.now();
		const st = await window.tryReactos.emulator.save_state();
		const saveMs = performance.now() - t;
		// In 8 MiB pieces: Playwright cannot take one message the size of the whole state.
		const piece = 8 * 1024 * 1024;
		for (let o = 0; o < st.byteLength; o += piece) {
			const r = await fetch(`${base}/__put/${window.tryReactos.stateName}.bin?offset=${o}`, { method: "POST", body: st.slice(o, o + piece) });
			if (!r.ok) throw new Error("put failed at " + o);
		}
		// The registers, with the machine halted: they cannot change between this and the state.
		const audio = card.getAc97State();
		const body = JSON.stringify(audio) + "\n";
		const r = await fetch(`${base}/__put/${window.tryReactos.stateName}.audio.json`, { method: "POST", body });
		if (!r.ok) throw new Error("put of the sound card's registers failed");
		return { bytes: st.byteLength, saveMs, audioBytes: body.length, codecReady: audio.nam[0x26 >> 1], guestVolume: audio.nam[0x18 >> 1], pcmOutBase: audio.ch[1].bdbar };
	}, BASE);
	console.log(JSON.stringify(info), "total ms", Date.now() - t0);
} finally {
	await s.close();
}
