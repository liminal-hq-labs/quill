// Fills the licences page's "This build" list from web-manifest.json, the manifest of the build the page is serving: the Quill commit, the Remix Builder
// commit, the disc and the image's hashes. The page is complete without it; a missing or old manifest leaves the fixed facts and the sentence above the list.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

(function () {
	"use strict";
	var list = document.querySelector("[data-build-list]");
	var none = document.querySelector("[data-build-none]");
	if (!list || !window.fetch) return;

	function item(label, value, href) {
		var li = document.createElement("li");
		li.appendChild(document.createTextNode(label + ": "));
		var code = document.createElement(href ? "a" : "code");
		if (href) code.href = href;
		else code.className = "licence-value";
		code.textContent = value;
		if (href) {
			var wrap = document.createElement("code");
			wrap.appendChild(code);
			code = wrap;
		}
		li.appendChild(code);
		list.appendChild(li);
	}

	function text(value) {
		return typeof value === "string" && value ? value : "";
	}

	fetch("web-manifest.json", { cache: "no-store" })
		.then(function (response) {
			if (!response.ok) throw new Error("no manifest");
			return response.json();
		})
		.then(function (m) {
			if (!m || typeof m !== "object") return;
			if (text(m.built)) item("Built", m.built);
			if (text(m.quill)) item("Quill commit", m.quill, "https://github.com/liminal-hq-labs/quill/commit/" + m.quill);
			if (text(m.remixBuilder)) item("Remix Builder commit", m.remixBuilder, "https://github.com/liminal-hq-labs/remix-builder/commit/" + m.remixBuilder);
			if (m.base && text(m.base.fork)) item("Fork commit", m.base.fork, "https://github.com/liminal-hq-labs/afterglow-for-reactos/commit/" + m.base.fork);
			if (m.base && text(m.base.iso)) item("Disc SHA-256", m.base.iso);
			if (text(m.partsSha256)) item("Disk parts SHA-256", m.partsSha256);
			if (text(m.stateSha256)) item("Saved desktop SHA-256", m.stateSha256);
			if (!list.children.length) return;
			list.hidden = false;
			if (none) none.hidden = true;
		})
		.catch(function () {});
})();
