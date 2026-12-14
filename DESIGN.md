---
name: china-sub
description: A dark screen that subtitles its own progress in one yellow line.
colors:
  subtitle-yellow: "#ffd21f"
  subtitle-yellow-hover: "#ffe066"
  fault-coral: "#ff7a6b"
  house-dark: "#0b0b0d"
  booth: "#111114"
  screen: "#17171b"
  raised: "#24242a"
  rule: "#3a3a40"
  caption-white: "#f2f2ee"
  muted: "#a9a9b0"
  dim: "#8a8a92"
  outline-black: "#000000"
typography:
  percent:
    fontFamily: "Barlow"
    fontSize: "76px"
    fontWeight: 800
  subtitle:
    fontFamily: "Barlow"
    fontSize: "34px"
    fontWeight: 800
  heading:
    fontFamily: "Barlow"
    fontSize: "20px"
    fontWeight: 600
  filename:
    fontFamily: "Barlow"
    fontSize: "17px"
    fontWeight: 600
  detail:
    fontFamily: "Barlow"
    fontSize: "16px"
    fontWeight: 600
  body:
    fontFamily: "Barlow"
    fontSize: "15px"
    fontWeight: 400
  button:
    fontFamily: "Barlow"
    fontSize: "15px"
    fontWeight: 600
  step:
    fontFamily: "Barlow"
    fontSize: "14px"
    fontWeight: 400
  small:
    fontFamily: "Barlow"
    fontSize: "13px"
    fontWeight: 400
  group-label:
    fontFamily: "Barlow"
    fontSize: "12.5px"
    fontWeight: 600
rounded:
  none: "0px"
  control: "4px"
spacing:
  item-y: "8px"
  item-x: "10px"
  group: "18px"
  indent: "22px"
  margin: "24px"
  frame-inset: "30px"
components:
  button-primary:
    backgroundColor: "{colors.subtitle-yellow}"
    textColor: "{colors.house-dark}"
    typography: "{typography.button}"
    rounded: "{rounded.control}"
    padding: "8px 18px"
    height: "40px"
  button-primary-hover:
    backgroundColor: "{colors.subtitle-yellow-hover}"
  button-outline:
    backgroundColor: "transparent"
    textColor: "{colors.caption-white}"
    typography: "{typography.button}"
    rounded: "{rounded.control}"
    padding: "8px 18px"
    height: "40px"
  button-outline-hover:
    backgroundColor: "{colors.raised}"
  button-quiet:
    backgroundColor: "transparent"
    textColor: "{colors.muted}"
    typography: "{typography.button}"
    rounded: "{rounded.control}"
    padding: "8px 18px"
    height: "40px"
  button-quiet-hover:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.caption-white}"
  screen-frame:
    backgroundColor: "{colors.screen}"
    rounded: "{rounded.none}"
  subtitle-line:
    textColor: "{colors.subtitle-yellow}"
    typography: "{typography.subtitle}"
  subtitle-line-error:
    textColor: "{colors.fault-coral}"
  progress-edge:
    backgroundColor: "{colors.subtitle-yellow}"
    rounded: "{rounded.none}"
    height: "6px"
  progress-edge-stopped:
    backgroundColor: "{colors.dim}"
  settings-column:
    backgroundColor: "{colors.booth}"
    width: "300px"
  text-input:
    backgroundColor: "{colors.screen}"
    textColor: "{colors.caption-white}"
    typography: "{typography.body}"
    rounded: "{rounded.control}"
---

# Design System: china-sub

## Overview

**Creative North Star: "Dải phụ đề" (The Subtitle Strip)**

The window is a cinema screen that subtitles its own progress. A near-black house surrounds one slightly lifted frame, and whatever the run is doing right now is written across the lower part of that frame as a single heavy yellow line with a black outline, the way a subtitle sits on a film. The line is large enough to read from across a desk, and it never moves: the reader learns one place to look and the state comes to them.

Everything else is quiet on purpose. The step list, the clock, the file name and the readiness notes are grey or off-white and small; they are there when the reader leans in. Colour is rationed so that yellow always means "this is the state of the run, or the one thing to press", and coral always means "something needs fixing". The system refuses the grey settings-form utility that converters usually ship: settings live in a side column that stays closed during the daily run.

The surface is one native Windows window drawn with egui. All sizes below are logical points; there is no CSS. Tokens are the constants at the top of `src/gui.rs` and the values set in its `theme` function.

**Key Characteristics:**
- One dark frame, one yellow status line in a fixed position, one yellow action.
- Barlow in three weights (Regular, SemiBold, ExtraBold), embedded, with Vietnamese diacritics.
- Flat tonal layering: five near-black steps, no drop shadows, hairline rules.
- Square frame and progress edge; controls carry a 4px corner.
- Text and painted dots only. No icons, no emoji, no illustration.

## Colors

A near-black neutral stack with exactly one accent and one fault colour.

### Primary
- **Subtitle Yellow** (#ffd21f): the status line in the frame, the progress edge, the fill of the one primary button, the dot of the step in progress. Also the 2px border of the frame while a file is dragged over it, the text caret, and (at 80/255 alpha) text selection.
- **Subtitle Yellow Hover** (#ffe066): hover fill of the primary button only.

### Secondary
- **Fault Coral** (#ff7a6b): the status line when the run failed, a dropped file was refused, or translation is blocked; the readiness note and its dot when a dependency is missing; the problem sentence at the top of the settings column.

### Neutral
- **House Dark** (#0b0b0d): window ground, top strip, control bar. Also the label colour on the primary button.
- **Booth** (#111114): the settings column.
- **Screen** (#17171b): the frame, and the well of text inputs.
- **Raised** (#24242a): resting fill of radios, hover and pressed fill of outline and quiet buttons.
- **Rule** (#3a3a40): frame border, progress track, quiet-button and input borders, panel separator.
- **Caption White** (#f2f2ee): reading text, the percent, the detail line, outline-button border and label, the keyboard focus ring.
- **Muted** (#a9a9b0): secondary text: readiness notes when all is well, the summary under the file name, finished steps, the clock, group labels.
- **Dim** (#8a8a92): steps not yet reached, and the progress fill once a run has stopped short.
- **Outline Black** (#000000): the outline behind subtitle text. Used nowhere else.

### Named Rules
**The Reserved Yellow Rule.** Yellow appears in four places a reader meets every run: the status line, the progress edge, the single primary action, and the marker of the step in progress. Its only other uses are transient input feedback (drop-target border, caret, selection). Nothing decorative is ever yellow.

**The One Primary Rule.** At most one yellow button is on screen. With no video it is "Chọn video…"; with a video it is "Dịch" and "Chọn video…" drops to outline; when done it is "Lưu bản sao…". While running there is none: "Huỷ" is an outline button.

**The Coral Means Fix Rule.** Errors and blockers use Fault Coral, never yellow. A cancelled run is not an error and keeps the yellow line.

**The Grey Until Wrong Rule.** Readiness text is Muted while everything is in place. It takes coral, and gains a coral dot, only when something needs fixing.

## Typography

**Display Font:** Barlow ExtraBold, for the status line and the percent.
**Body Font:** Barlow Regular, with Barlow SemiBold for emphasis and controls. All three are embedded from `assets/`; egui's default fonts stay behind them as fallback, which is what renders Chinese source lines.

**Character:** a condensed-leaning grotesque that stays legible at subtitle weight with stacked Vietnamese diacritics. Hierarchy comes from weight and a steep size jump, not from colour.

### Hierarchy
- **Percent** (ExtraBold, 76; 52 when the frame is narrower than 520): the run's progress, top right of the frame. The "%" sign is set at 0.36 of that size on the same baseline.
- **Subtitle** (ExtraBold, 34; 26 when narrow): the status line. Centred, black outline.
- **Heading** (SemiBold, 20): the "Cài đặt" title of the settings column.
- **Filename** (SemiBold, 17): the video name in the control bar, truncated.
- **Detail** (SemiBold, 16): the line under the subtitle, Caption White, up to four rows.
- **Body** (Regular, 15): radio labels, inputs, problem sentences.
- **Button** (SemiBold, 15): all button labels.
- **Step** (Regular, 14; SemiBold for the step in progress or the one a run stopped at): the step list, the clock and its label. The product name in the top strip is SemiBold 14 in capitals.
- **Small** (Regular, 13): readiness notes, the summary under the file name, hints in settings.
- **Group label** (SemiBold, 12.5, capitals, Muted): the legend over a group of radios in the settings column. It labels a control group and is used nowhere else.

### Named Rules
**The Fixed Cell Rule.** egui cannot switch on tabular figures and Barlow's digits differ in width, so the running clock is painted digit by digit, right-aligned, each digit centred in a cell the width of "0" (`tabular`). Any number that ticks while the reader watches is drawn this way.

## Layout

One fixed arrangement, 900 by 600 by default, 720 by 480 minimum.

- **Top strip** (52 high, House Dark): product name left, readiness notes right.
- **Frame** (fills the middle, inset 24 from the window sides): step list top left (first row 30 from the top, rows 25 apart, marker 30 and text 44 from the left edge); percent top right (18 from the top, 28 from the right) with the clock beneath; status line centred in the lower part with the detail line 8 below it; progress edge along the bottom.
- **Control bar** (84 high, House Dark): file name and summary left, buttons right in the order quiet, outline, primary.
- **Settings column** (300 wide, Booth, not resizable): opens at the right and narrows the frame. Its scroll bar is always visible so hidden content is evident.

Horizontal margin is 24 throughout. Default item spacing is 10 by 8; the settings column tightens rows to 5 and opens each group with an 18 gap; nested choices indent 22.

**The Still Line Rule.** The status line is anchored from the bottom of the frame: 30 of clearance, then room for two detail rows whether or not there is a detail, then the line. It therefore sits at the same height in every state, and only moves up if a detail runs to three or four rows.

**Narrow frame.** Below a frame width of 520 the step list is dropped and the percent and subtitle step down a size. The step list is also hidden while there is no video and nothing has run.

## Elevation & Depth

Flat. Depth is tonal: House Dark, Booth, Screen, Raised, Rule, each a small step lighter, separated by 1px rules. No panel, button or column casts a drop shadow.

The one place black sits behind something is the subtitle text, and that is an outline, not elevation: the status line is drawn eight times in black at offsets of 2 to 2.5 around the glyphs before the coloured pass, and the detail line has a single black copy 1.5 below it. This is the device the world is named for; it belongs to text inside the frame and nowhere else.

## Shapes

- The frame, the progress edge and its track, and all panels are square (0 radius).
- Controls (buttons, radios' hit areas, text inputs) carry a 4 radius.
- Borders are hairlines: 1 in Rule for the frame, inputs and quiet buttons; 1.5 in Caption White for outline buttons; 2 only for state (keyboard focus in Caption White, drop target in Subtitle Yellow).
- The only drawn marks are circles: step markers (radius 3.5 to 4.5) and the coral readiness dot (radius 4).

## Components

### Buttons
One function, three kinds, all 40 high minimum with 18 by 8 padding, SemiBold 15 labels and a 4 radius.
- **Primary:** Subtitle Yellow fill, House Dark label, no border. Hover lightens to Subtitle Yellow Hover.
- **Outline:** transparent, 1.5 Caption White border, Caption White label. Hover and pressed fill with Raised.
- **Quiet:** transparent, 1 Rule border, Muted label. Hover and pressed fill with Raised and lift the label to Caption White. Used for "Cài đặt".
- **Focus:** a 2 Caption White ring expanded 3 beyond the button. A button gives up focus when clicked, so a control that appears in the same place cannot be triggered by the next Enter.
- **Disabled:** egui's default fade; "Dịch" is disabled while something blocks translation.

### Status line (signature)
ExtraBold 34, centred, black outline, Subtitle Yellow; Fault Coral for failure, refusal and blockers. One short sentence in plain Vietnamese stating the state ("Đã dịch 412 trên 960 dòng"). Beneath it a Caption White detail line gives the next fact: the current source line, the step position, the CSV path, or what to do about a problem.

### Frame
Screen fill, 1 Rule border, square. Border becomes 2 Subtitle Yellow while a file is dragged over the window and no run is in progress.

### Step list
Five rows, 14 text with a circle marker.
- **In progress:** filled Subtitle Yellow dot (4.5), SemiBold Caption White, with a running time.
- **Stopped here:** Caption White ring (4, 1.5 stroke), SemiBold Caption White, "dừng ở đây".
- **Done:** filled Muted dot (3.5), Muted text, with the time it took.
- **Not reached:** Dim ring (3.5, 1 stroke), Dim text; "bỏ qua" when skipped.

### Percent and clock
Caption White percent at display size with a small "%" on its baseline; below it, right-aligned, a Muted 14 label ("Đã chạy" or "Tổng thời gian") and the fixed-cell clock. Hidden until a run has started.

### Progress edge
A 6-high square bar along the bottom of the frame: Rule track, Subtitle Yellow fill, eased over 0.25s. The fill turns Dim and stays where it was when a run is cancelled or fails. Hidden until a run has started.

### Readiness notes
Small Muted statements of what the app knows for certain ("ffmpeg đã cài", "Claude Code đã cài"). A missing item turns Fault Coral and gains a coral dot.

### Settings column
Heading, then groups of radios under capitalised group labels; a choice reveals its sub-choices indented beneath it. Radios are 18 wide, Raised at rest, Rule on hover, with a Caption White dot. Text inputs have a Screen well, 1 Rule border (Muted on hover), a 2 Caption White focus ring and a yellow caret. The whole column is disabled, with a one-line explanation, while a run is in progress.

### Two-step cancel
"Huỷ" does not cancel. The first press relabels the button "Bấm lần nữa để huỷ" for four seconds; a second press inside that window cancels and the button becomes a disabled "Đang dừng…". No dialog is used.

## Do's and Don'ts

### Do:
- **Do** state the run's condition as one sentence in the status line, at its fixed position, in every state, including empty, blocked, cancelled and failed.
- **Do** keep yellow (#ffd21f) to the status line, the progress edge, the single primary button and the in-progress step marker, plus drop-target border, caret and selection.
- **Do** use Fault Coral (#ff7a6b) for anything the reader must fix, and say what to do next in the detail line.
- **Do** keep readiness and secondary text in Muted (#a9a9b0) until something is wrong.
- **Do** draw ticking numbers with the fixed-cell painter so they do not jitter.
- **Do** keep the black outline on text set inside the frame; it is what makes it a subtitle.
- **Do** guard a destructive action on a long run with a second press of the same button.
- **Do** build new controls from the three button kinds and the stock radio and text input as themed.

### Don't:
- **Don't** show two yellow buttons at once, or colour a cancel or secondary action yellow.
- **Don't** use yellow for an error, or coral for a state that needs no fixing (a cancelled run stays yellow).
- **Don't** add icons, emoji or glyph marks; markers are painted circles and everything else is words.
- **Don't** put drop shadows, glows or gradients on panels and controls; depth is the five-step neutral stack and 1px rules.
- **Don't** apply the black text outline outside the frame.
- **Don't** round the frame or the progress edge; 4 is for controls only.
- **Don't** let a state change move the status line or the buttons' right edge.
- **Don't** use capitalised group labels outside the settings column's control groups.
