#!/usr/bin/env python3
# What the data workflow (.github/workflows/reactos-remix.yml) reads and writes besides the build: it holds the saved state's check to `failures: []`, writes the job
# summary and writes the release notes, all from the staged web-manifest.json and the pack's own files. Nothing is fetched or uploaded here.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: python3 -I site/try-reactos/remix/report.py state-result LOG
#        python3 -I site/try-reactos/remix/report.py summary --site DIR --dist DIST --pack DIR [--kvm yes|no] [--win16 OUTCOME] [--elapsed SECONDS] [--ref REF] [--publish true|false] [--tag TAG]
#        python3 -I site/try-reactos/remix/report.py notes --site DIR --pack DIR --repo OWNER/NAME
#   state-result  LOG is check-state.sh's output; every JSON line that has a "failures" list must have it empty (and there must be one), or the exit status is 1
#   summary       Markdown for $GITHUB_STEP_SUMMARY: sizes, hashes, pins, timings, KVM, the line for web-data.pin
#   notes         Markdown for the release: what it is, what it is based on, the pins and hashes, the source and the written offer

import argparse
import json
import os
import sys


def load(path):
	with open(path, encoding="utf-8") as f:
		return json.load(f)


def read(path):
	with open(path, encoding="utf-8") as f:
		return f.read()


def state_result(log):
	# Every result line that has a "failures" list counts (check-state.ts and check-spelling.ts each print one), and each must be empty.
	found = []
	for line in read(log).splitlines():
		line = line.strip()
		if not line.startswith("{"):
			continue
		try:
			item = json.loads(line)
		except ValueError:
			continue
		if isinstance(item, dict) and isinstance(item.get("failures"), list):
			found.append(item)
	if not found:
		print("report: the state check printed no result line with a failures list", file=sys.stderr)
		return 1
	for item in found:
		if item["failures"] != []:
			print("report: the state check failed: " + json.dumps(item["failures"]), file=sys.stderr)
			return 1
	print("report: the state check passed (failures: [])")
	return 0


def facts(site, pack):
	manifest = load(os.path.join(site, "web-manifest.json"))
	base = manifest.get("base") or {}
	pin = read(os.path.join(pack, "pin-line.txt")).strip()
	parts = pin.split(" ")
	if len(parts) != 3:
		raise SystemExit("report: pin-line.txt is not `URL SHA256 SIZE`")
	tar_name = parts[0].rsplit("/", 1)[-1]
	return {
		"built": manifest.get("built", ""),
		"quill": manifest.get("quill", ""),
		"builder": manifest.get("remixBuilder", ""),
		"fork": base.get("fork", ""),
		"iso": base.get("iso", ""),
		"parts": manifest.get("partsSha256", ""),
		"state": manifest.get("stateSha256", ""),
		"state_bytes": manifest.get("stateBytes", 0),
		"image_size": manifest.get("imageSize", 0),
		"pin": pin,
		"url": parts[0],
		"tar_sha": parts[1],
		"tar_size": int(parts[2]),
		"tar_name": tar_name,
	}


def mb(n):
	return "%.1f MB" % (int(n) / 1e6)


def summary(args):
	f = facts(args.site, args.pack)
	out = ["## Quill on ReactOS: the data build", ""]
	out += ["| | |", "|---|---|"]
	out += ["| Tar | `%s`, %s (%d bytes) |" % (f["tar_name"], mb(f["tar_size"]), f["tar_size"])]
	out += ["| Tar SHA-256 | `%s` |" % f["tar_sha"]]
	out += ["| Saved desktop | %s (%s bytes), SHA-256 `%s` |" % (mb(f["state_bytes"]), f["state_bytes"], f["state"])]
	out += ["| Disk parts SHA-256 | `%s` |" % f["parts"]]
	out += ["| Disc SHA-256 | `%s` |" % f["iso"]]
	out += ["| Fork commit | `%s` |" % f["fork"]]
	out += ["| Quill commit | `%s` |" % f["quill"]]
	out += ["| Remix Builder commit | `%s` |" % f["builder"]]
	out += ["| Ref | `%s` |" % args.ref]
	out += ["| KVM | %s |" % args.kvm]
	out += ["| Windows 3.x shortcut check | %s |" % args.win16]
	if args.elapsed is not None:
		out += ["| Elapsed | %d min %d s |" % divmod(int(args.elapsed), 60)]
	out += [""]
	build_manifest = os.path.join(args.dist, "build-manifest.json")
	if os.path.isfile(build_manifest):
		timings = load(build_manifest).get("timings_seconds") or {}
		if timings:
			out += ["| Stage | Seconds |", "|---|---:|"] + ["| %s | %s |" % (k, v) for k, v in timings.items()] + [""]
	out += ["### The line for `site/try-reactos/web-data.pin`", "", "It is valid only once a release named `%s` holds this tar." % args.tag, "", "```text", f["pin"], "```", ""]
	if args.publish == "true":
		out += ["The publish job follows this one and creates the pre-release `%s`; it stops if that release or tag exists." % args.tag]
	else:
		out += ["`publish` was false: nothing was released. The artefact `reactos-remix-data` holds the files that a release would."]
	print("\n".join(out))


def notes(args):
	f = facts(args.site, args.pack)
	short = f["fork"][:7]
	out = [
		"An **unofficial** build of ReactOS 0.4.16 made by Liminal HQ Labs, through Afterglow for ReactOS 0.1.0 alpha 2 (fork commit `%s`), for the Quill on ReactOS page. It is not made, endorsed or supported by the ReactOS Project." % short,
		"",
		"**Pre-release and experimental.** It has been tried in virtual machines and in the v86 emulator on Quill's page only. It is not for installing on a real computer.",
		"",
		"## What this is",
		"",
		"The disk parts and the saved desktop that the page loads: Quill, a word processor for DOS, Windows 3.1 and Windows 95, running on ReactOS with the Afterglow desktop. The page fetches them by the line in `site/try-reactos/web-data.pin`, which names the tar below and its SHA-256.",
		"",
		"## Hashes and pins",
		"",
		"| | |",
		"|---|---|",
		"| Tar | `%s`, %d bytes, SHA-256 `%s` |" % (f["tar_name"], f["tar_size"], f["tar_sha"]),
		"| Saved desktop | %s bytes, SHA-256 `%s` |" % (f["state_bytes"], f["state"]),
		"| Disk parts | SHA-256 `%s` |" % f["parts"],
		"| Base disc (Afterglow for ReactOS 0.1.0 alpha 2) | SHA-256 `%s` |" % f["iso"],
		"| Fork commit | `%s`, <https://github.com/liminal-hq-labs/afterglow-for-reactos/tree/%s> |" % (f["fork"], f["fork"]),
		"| Quill commit | `%s` |" % f["quill"],
		"| Remix Builder commit | `%s` |" % f["builder"],
		"| Built | %s |" % f["built"],
		"",
		"```text",
		f["pin"],
		"```",
		"",
		"`SHA256SUMS` holds the sum of every file in this release.",
		"",
		"## Source and the written offer",
		"",
		"`SOURCE.txt` lists every source of the image and where to get it, `CREDITS.txt` the credits, `REMIX-CHANGES.txt` every change made to the disc, and `LICENSES.tar` the licence texts; `licences.md` says what is in the release. The corresponding source for the ReactOS parts is the fork repository at the commit above. If you cannot get the source of any program in the image that is under the GNU General Public Licence or the GNU Lesser General Public Licence from the addresses in `SOURCE.txt`, ask in Quill's issue tracker, <https://github.com/%s/issues>, and say which build you were served. The offer is valid for at least three years from the date you were served the image, and any charge will be no more than the cost of physically providing the copy." % args.repo,
		"",
		"ReactOS is a trademark of the ReactOS Project. Windows is a trademark of Microsoft.",
	]
	print("\n".join(out))


def main(argv):
	parser = argparse.ArgumentParser(prog="report.py")
	sub = parser.add_subparsers(dest="command", required=True)
	p = sub.add_parser("state-result")
	p.add_argument("log")
	p = sub.add_parser("summary")
	p.add_argument("--site", required=True)
	p.add_argument("--dist", required=True)
	p.add_argument("--pack", required=True)
	p.add_argument("--kvm", default="unknown")
	p.add_argument("--win16", default="not run")
	p.add_argument("--elapsed", type=int, default=None)
	p.add_argument("--ref", default="")
	p.add_argument("--publish", default="false")
	p.add_argument("--tag", default="try-reactos-data-0.1.0-alpha.2")
	p = sub.add_parser("notes")
	p.add_argument("--site", required=True)
	p.add_argument("--pack", required=True)
	p.add_argument("--repo", required=True)
	args = parser.parse_args(argv)
	if args.command == "state-result":
		return state_result(args.log)
	if args.command == "summary":
		summary(args)
	else:
		notes(args)
	return 0


if __name__ == "__main__":
	sys.exit(main(sys.argv[1:]))
