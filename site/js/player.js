// The player shell for the try pages: toolbar, panels, drawer, tips, status line and cover. It knows nothing of v86 or js-dos.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

// A classic script (no build step) setting globalThis.QuillPlayer. Each call is given the element it works on and queries only inside it;
// a page changes state with attributes (hidden, disabled, aria-*, data-power) and the shell follows. See site/README.md, "The player".
//
//   toolbar(root, { drawer }), drawer(dialog), tips(card, list, key, options), status(el), cover(stage), icons.ensure(document)

(function (global) {
	"use strict";

	const SYMBOLS = {
		play: '<path d="M8 5.5v13l10.5-6.5z" fill="currentColor"/>',
		power: '<path d="M12 3v8M6.6 6.6a7.5 7.5 0 1 0 10.8 0" S/>',
		restart: '<path d="M4.5 12a7.5 7.5 0 1 0 2.2-5.3M4.5 4v4.5H9" S/>',
		stop: '<rect x="6" y="6" width="12" height="12" rx="1.5" fill="currentColor"/>',
		sound: '<path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4z" fill="currentColor"/><path d="M15.5 9a4.2 4.2 0 0 1 0 6M18 6.5a7.8 7.8 0 0 1 0 11" S/>',
		mute: '<path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4z" fill="currentColor"/><path d="M16 9.5l5 5M21 9.5l-5 5" S/>',
		mic: '<rect x="9" y="3" width="6" height="11" rx="3" fill="currentColor"/><path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21" S/>',
		clip: '<rect x="5" y="4.5" width="14" height="16.5" rx="2" S/><rect x="8.5" y="2.5" width="7" height="4" rx="1" fill="currentColor"/>',
		"to-host": '<rect x="3" y="4" width="11" height="8" rx="1" S/><path d="M8.5 15v4.5h12M17 16l3.5 3.5L17 23" S/>',
		"to-pc": '<rect x="10" y="12" width="11" height="8" rx="1" S/><path d="M15.5 9V4.5h-12M7 1l-3.5 3.5L7 8" S/>',
		disc: '<circle cx="12" cy="12" r="9" S/><circle cx="12" cy="12" r="2.5" fill="currentColor"/>',
		eject: '<path d="M12 5l7 8H5z" fill="currentColor"/><rect x="5" y="16" width="14" height="2.5" rx="1" fill="currentColor"/>',
		full: '<path d="M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5" S/>',
		display: '<rect x="3" y="4" width="18" height="12.5" rx="1.5" S/><path d="M9 20.5h6M12 16.5v4" S/>',
		keys: '<rect x="2.5" y="6" width="19" height="12" rx="2" S/><path d="M6 10h1M9.5 10h1M13 10h1M16.5 10h1M8 14h8" S/>',
		settings: '<path d="M4 7h10M18 7h2M4 17h4M12 17h8" S/><circle cx="16" cy="7" r="2.3" S/><circle cx="10" cy="17" r="2.3" S/>',
		help: '<circle cx="12" cy="12" r="9" S/><path d="M9.5 9.5a2.6 2.6 0 1 1 3.6 2.4c-.7.3-1.1.9-1.1 1.6v.5" S/><circle cx="12" cy="17.2" r="1.2" fill="currentColor"/>',
		caret: '<path d="M6 9.5l6 6 6-6" S/>',
		bulb: '<path d="M9 18h6M10 21h4M12 3a6 6 0 0 0-3.5 10.9c.6.4 1 1.1 1 1.9V16h5v-.2c0-.8.4-1.5 1-1.9A6 6 0 0 0 12 3z" S/>',
	};
	const STROKE = 'fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"';

	function sprite() {
		let out = '<svg id="qp-icons" width="0" height="0" style="position:absolute" aria-hidden="true"><defs>';
		for (const [name, body] of Object.entries(SYMBOLS)) out += `<symbol id="i-${name}" viewBox="0 0 24 24">${body.replace(/ S\/>/g, " " + STROKE + "/>")}</symbol>`;
		return out + "</defs></svg>";
	}

	const icons = {
		sprite,
		ensure(doc) {
			if (!doc || !doc.body || doc.getElementById("qp-icons")) return false;
			doc.body.insertAdjacentHTML("afterbegin", sprite());
			return true;
		},
	};

	const FOCUSABLE = "button, input, select, textarea, a[href]";
	const safeStorage = () => {
		try {
			return global.localStorage;
		} catch (error) {
			return null;
		}
	};
	const isHidden = (el, stop) => {
		for (let node = el; node && node !== stop; node = node.parentNode) if (node.hidden) return true;
	};
	const drawn = (el) => !el.getClientRects || el.getClientRects().length > 0;
	const inDialog = (el) => !!el.closest('[role="dialog"]');
	const byId = (root, id) => (id ? root.querySelector('[id="' + id + '"]') : null);
	const focusables = (box) => [...box.querySelectorAll(FOCUSABLE)].filter((el) => !el.disabled && !isHidden(el, box) && drawn(el));
	const step = (key, at, size) => ({ ArrowRight: (at + 1) % size, ArrowLeft: (at + size - 1) % size, Home: 0, End: size - 1 })[key];
	const viewOf = (el) => (el.ownerDocument && el.ownerDocument.defaultView) || global;

	function toolbar(root, options = {}) {
		const bar = root.querySelector('[role="toolbar"]');
		const doc = root.ownerDocument;
		const win = viewOf(root);
		let openButton = null;
		let stop = null;

		const panelOf = (button) => {
			const panel = byId(root, button.getAttribute("aria-controls"));
			return panel && panel.getAttribute("role") === "dialog" ? panel : null;
		};
		const items = () => [...bar.querySelectorAll("button")].filter((b) => !inDialog(b) && !b.disabled && !isHidden(b, bar) && drawn(b));
		const setStop = (button) => {
			stop = button;
			for (const item of bar.querySelectorAll("button")) if (!inDialog(item)) item.setAttribute("tabindex", item === button ? "0" : "-1");
		};

		function refresh() {
			let first = true;
			for (const group of bar.querySelectorAll(".qp-group")) {
				const controls = [...group.querySelectorAll("button")].filter((b) => !inDialog(b));
				const empty = controls.every((b) => b.hidden);
				if (group.hidden !== empty) group.hidden = empty;
				if (!empty && first) group.setAttribute("data-first", "");
				else group.removeAttribute("data-first");
				first = first && empty;
			}
			if (openButton && (openButton.hidden || openButton.disabled || isHidden(openButton, bar))) close(false);
			const list = items();
			setStop(list.includes(stop) ? stop : list[0] || null);
		}

		function close(returnFocus) {
			if (!openButton) return;
			const button = openButton;
			openButton = null;
			const panel = panelOf(button);
			if (panel) panel.hidden = true;
			button.setAttribute("aria-expanded", "false");
			if (returnFocus) button.focus();
			return true;
		}

		function open(button) {
			const panel = panelOf(button);
			if (!panel || button.disabled || button.hidden) return;
			if (openButton && openButton !== button) close(false);
			panel.hidden = false;
			button.setAttribute("aria-expanded", "true");
			openButton = button;
			panel.removeAttribute("data-align");
			if (panel.getBoundingClientRect && win.innerWidth && panel.getBoundingClientRect().right > win.innerWidth - 8) panel.setAttribute("data-align", "end");
			setStop(button);
			const inside = focusables(panel);
			const target = inside.find((el) => el.hasAttribute("data-autofocus")) || inside[0];
			if (!target) panel.setAttribute("tabindex", "-1");
			(target || panel).focus();
		}

		doc.addEventListener("click", (event) => {
			const target = event.target;
			const button = target.closest && target.closest("button");
			const mine = button && bar.contains(button) && !inDialog(button);
			if (mine && panelOf(button)) return openButton === button ? close(false) : open(button);
			if (openButton && !panelOf(openButton).contains(target)) close(false);
			const name = mine && button.getAttribute("data-drawer-open");
			if (name && options.drawer) options.drawer.open(name, button);
		});
		root.addEventListener("keydown", (event) => {
			if (event.key === "Escape" && openButton) {
				event.preventDefault();
				event.stopPropagation();
				close(true);
				return;
			}
			const list = items();
			const at = list.indexOf(event.target);
			const to = at < 0 ? undefined : step(event.key, at, list.length);
			if (to === undefined) return;
			event.preventDefault();
			close(false);
			setStop(list[to]);
			list[to].focus();
		});
		root.addEventListener("focusin", (event) => {
			if (items().includes(event.target)) setStop(event.target);
		});
		if (win.MutationObserver) new win.MutationObserver(refresh).observe(bar, { subtree: true, attributes: true, attributeFilter: ["hidden", "disabled"] });
		if (win.addEventListener) win.addEventListener("resize", refresh);
		refresh();
		return { refresh, open, close };
	}

	function drawer(dialog) {
		const tabs = [...dialog.querySelectorAll('[role="tab"]')];
		const title = dialog.querySelector("[data-drawer-title]");
		let opener = null;
		let selected = tabs[0] || null;

		function select(name, focus) {
			selected = tabs.find((tab) => tab.getAttribute("data-tab") === name) || selected;
			for (const tab of tabs) {
				const on = tab === selected;
				tab.setAttribute("aria-selected", String(on));
				tab.setAttribute("tabindex", on ? "0" : "-1");
				const panel = byId(dialog, tab.getAttribute("aria-controls"));
				if (panel) panel.hidden = !on;
			}
			if (title && selected) title.textContent = selected.textContent.trim();
			if (focus && selected) selected.focus();
		}
		function open(name, from) {
			opener = from || null;
			select(name);
			dialog.showModal();
			selected.focus();
		}
		function close() {
			if (dialog.open) dialog.close();
		}
		dialog.addEventListener("close", () => {
			const back = opener;
			opener = null;
			if (back && back.focus) back.focus();
		});
		dialog.addEventListener("click", (event) => {
			if (event.target === dialog) return close();
			const button = event.target.closest && event.target.closest("button");
			if (!button) return;
			if (button.hasAttribute("data-drawer-close")) close();
			else if (tabs.includes(button)) select(button.getAttribute("data-tab"));
		});
		dialog.addEventListener("keydown", (event) => {
			if (event.key === "Escape") {
				event.preventDefault();
				close();
			} else if (event.key === "Tab") {
				const list = focusables(dialog).filter((el) => el.getAttribute("tabindex") !== "-1");
				if (!list.length) return;
				const active = dialog.ownerDocument.activeElement;
				const edge = event.shiftKey ? list[0] : list[list.length - 1];
				if (active === edge || !list.includes(active)) {
					event.preventDefault();
					(event.shiftKey ? list[list.length - 1] : list[0]).focus();
				}
			} else if (tabs.includes(event.target) && ["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) {
				const at = tabs.indexOf(event.target);
				const to = step(event.key, at, tabs.length);
				event.preventDefault();
				select(tabs[to].getAttribute("data-tab"), true);
			}
		});
		select(selected && selected.getAttribute("data-tab"));
		return { open, close, select };
	}

	// `code` in a tip becomes <kbd>, built as a node, so a tip never carries markup of its own.
	function fill(el, text) {
		el.textContent = "";
		String(text).split("`").forEach((part, at) => {
			if (!part) return;
			const node = el.ownerDocument.createElement(at % 2 ? "kbd" : "span");
			node.textContent = part;
			el.appendChild(node);
		});
	}

	function tips(card, list, key, options = {}) {
		const storage = options.storage !== undefined ? options.storage : safeStorage();
		const format = options.format || ((n, total) => "Tip " + n + " of " + total);
		const happened = new Set();
		const entries = list.map((tip) => (typeof tip === "string" ? { text: tip } : tip));
		// A missing or blocked storage throws on first use; the choice then lasts for this visit only.
		const read = () => {
			try {
				return storage.getItem(key);
			} catch (error) {
				return null;
			}
		};
		const write = (value) => {
			try {
				if (value) storage.setItem(key, value);
				else storage.removeItem(key);
			} catch (error) {}
		};
		let active = false;
		let off = read() === "hidden";
		let current = null;
		const ready = () => entries.filter((tip) => !tip.after || happened.has(tip.after));
		const part = (name) => card.querySelector("[data-tip-" + name + "]");

		function render() {
			const shown = ready();
			if (!shown.includes(current)) current = shown[0] || null;
			card.hidden = !active || off || !current;
			if (!current) return;
			fill(part("text"), current.text);
			const count = part("count");
			if (count) count.textContent = format(shown.indexOf(current) + 1, shown.length);
			const next = part("next");
			if (next) next.hidden = shown.length < 2;
		}
		function next() {
			const shown = ready();
			current = shown[(shown.indexOf(current) + 1) % shown.length] || null;
			render();
		}
		function hide() {
			off = true;
			write("hidden");
			render();
			if (options.onHide) options.onHide();
		}
		function show() {
			off = false;
			current = null;
			write("");
			render();
		}
		card.addEventListener("click", (event) => {
			const button = event.target.closest && event.target.closest("button");
			if (!button) return;
			if (button.hasAttribute("data-tip-next")) next();
			else if (button.hasAttribute("data-tip-hide")) hide();
		});
		render();
		return {
			next,
			hide,
			show,
			setActive(value) {
				active = !!value;
				render();
			},
			ready(name) {
				happened.add(name);
				render();
			},
		};
	}

	function status(el) {
		let base = el.textContent;
		let timer = null;
		const settle = () => clearTimeout(timer);
		if (!el.getAttribute("role")) el.setAttribute("role", "status");
		return {
			say(text) {
				settle();
				base = text;
				el.textContent = text;
			},
			echo(text, ms = 5000) {
				settle();
				el.textContent = text;
				timer = setTimeout(() => {
					el.textContent = base;
				}, ms);
			},
		};
	}

	function cover(stage) {
		const layer = stage.querySelector("[data-cover]");
		const cards = [...layer.querySelectorAll("[data-cover-state]")];
		return {
			show(name) {
				for (const card of cards) card.hidden = card.getAttribute("data-cover-state") !== name;
				const any = cards.some((card) => !card.hidden);
				layer.hidden = !any;
				return any;
			},
			// value is 0 to 1, or null for an indeterminate bar; label is the words beside it ("6 of 16 MB").
			progress(value, label) {
				const bar = layer.querySelector('[role="progressbar"]');
				const text = layer.querySelector("[data-cover-progress]");
				if (bar) {
					const known = typeof value === "number";
					if (known) bar.removeAttribute("data-indeterminate");
					else bar.setAttribute("data-indeterminate", "");
					if (known) bar.setAttribute("aria-valuenow", String(Math.round(value * 100)));
					else bar.removeAttribute("aria-valuenow");
					bar.firstElementChild.style.width = known ? Math.round(value * 100) + "%" : "";
				}
				if (text && label !== undefined) text.textContent = label;
			},
		};
	}

	global.QuillPlayer = { toolbar, drawer, tips, status, cover, icons };
	icons.ensure(global.document);
})(globalThis);
