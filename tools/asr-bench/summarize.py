#!/usr/bin/env python3
"""Summarizes whisper-bench JSONL runs: RTF, peak RSS, chosen languages, script mix.

Usage: python3 -I summarize.py <out dir> [--text]
"""
import json
import pathlib
import re
import sys

HEBREW = re.compile(r"[֐-׿]")
LATIN = re.compile(r"[A-Za-zÀ-ÿ]")


def script_mix(text):
    he, la = len(HEBREW.findall(text)), len(LATIN.findall(text))
    return f"he {he * 100 // max(he + la, 1)}%"


def main():
    out = pathlib.Path(sys.argv[1])
    show_text = "--text" in sys.argv
    print("| run | clip | RTF | peak RSS MB | languages | script |")
    print("| --- | --- | --- | --- | --- | --- |")
    totals = {}
    for path in sorted(out.glob("*.jsonl")):
        for line in path.read_text().splitlines():
            r = json.loads(line)
            clip = pathlib.Path(r["clip"]).stem
            text = " ".join(s["text"] for s in r["segments"])
            if r["windows"]:
                langs = " ".join(w["lang"] for w in r["windows"])
            else:
                langs = f"whole={r['whole_lang']}"
            t = totals.setdefault(path.stem, [0.0, 0.0, 0])
            t[0] += r["wall_s"]; t[1] += r["audio_s"]; t[2] = max(t[2], r.get("peak_rss_mb", 0))
            print(f"| {path.stem} | {clip} | {r['rtf']:.3f} | {r.get('peak_rss_mb', '')} | {langs} | {script_mix(text)} |")
            if show_text:
                print(f"\n> {text}\n")
    print("\n| run | total RTF | peak RSS MB |\n| --- | --- | --- |")
    for k, (w, a, m) in totals.items():
        print(f"| {k} | {w / a:.3f} | {m} |")


if __name__ == "__main__":
    main()
