# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

A small subtitle team (translators and editors) working for the project owner. They are not technical: they follow `HUONG-DAN.md`, open the tool from the Start Menu, and never touch a terminal. They read Vietnamese; they are fluent in the vocabulary of subtitling (sub cứng, lời thoại, timing) but not of software.

## Product Purpose

china-sub turns a Chinese video into a Vietnamese subtitle sheet: one CSV with id, start, end, Chinese line, Vietnamese line, and a QA note. Success is a CSV the editor can take straight into their subtitle workflow, with risky lines already flagged.

## Positioning

The whole pipeline runs from one window on the team member's own Windows machine: it reads burned-in subtitles off the picture (OCR) or listens to the speech, builds a glossary of names and forms of address first, translates against a house style guide, then runs an adversarial review and a QA pass before writing the file.

## Operating Context

- Videos are long and a run takes tens of minutes. The team member starts it, goes back to other work, and glances at the window now and then to see how far it has got.
- One video per run. The CSV is written next to the video.
- The window sits beside other desktop apps on a Windows PC.

## Capabilities and Constraints

- The surface is a native Windows window drawn with egui (Rust), not HTML. `Platform` says `web` only because the schema has no desktop value.
- Fixed functions: choose a video (browse or drag-and-drop), start a translation, see progress, cancel, get the CSV path, save a copy elsewhere.
- Settings: where the source lines come from (auto, OCR, speech), and how translation is done (directly through a signed-in Claude Code, Codex CLI or Antigravity CLI, or through the Claude API with a key that is never saved to disk).
- Readiness the tool can report: ffmpeg present, chosen translation route available.
- Pipeline steps the tool reports while running: check for burned-in subtitles, read source lines, build glossary, translate (with a line counter), adversarial review, QA.
- Interface language is Vietnamese. Text shown includes Chinese source lines in the log.
- Undecided: batch runs of several videos; in-app preview of the translated lines.

## Brand Commitments

- Name: china-sub. No logo, palette, or typeface has been committed.

## Evidence on Hand

- `docs/STYLE_GUIDE.md`: the translation style guide the tool enforces.
- `HUONG-DAN.md`: the team's step-by-step guide.
- No screenshots of real team runs, no usage numbers.

## Product Principles

1. The window answers "how far along is it, and is it still alive?" at a glance from across the desk.
2. A team member should never need the terminal or the guide to finish a run.
3. Settings are set once and stay out of the way of the daily run.
4. Problems say what went wrong and what to do next, in Vietnamese.
