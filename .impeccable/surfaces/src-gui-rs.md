---
version: 1
slug: "src-gui-rs"
primary_target: "src/gui.rs"
related_targets: []
---

# china-sub main window

- Scope: the single native window in `src/gui.rs` (egui). Mode: Operate.
- Audience and job: a non-technical subtitle team member starts a long translation run and glances back to see how far it has got.
- Constraints: Vietnamese interface, Chinese source lines appear in status text, native egui drawing only, window 900x600 with a 720x480 minimum.
- Open decisions: batch runs; in-app preview of translated lines.

## Direction contract

**THESIS:** The window is a cinema screen that subtitles its own progress: the state of the run is always one large yellow subtitle line. It refuses the grey settings-form utility every converter ships.

**OWN-WORLD:** Near-black ground #0b0b0d, a slightly lifted 16:9-like frame #17171b ruled in #3a3a40, subtitle yellow #ffd21f with a black outline, off-white #f2f2ee for reading text, grey #a9a9b0 for secondary. Barlow in three weights; numerals tabular. Yellow is reserved for the subtitle line, the progress edge, and the one primary action.

**STORY:** The team member sees at a glance which step is running, how many lines are done, and that it is alive; when it ends they see where the CSV is and can save a copy.

**FIRST VIEWPORT:** Top strip with the product name and readiness. The frame fills the middle: step list top-left, percent at display size top-right with elapsed time under it, the subtitle line centred in the lower third with a white detail line beneath, a yellow progress edge along the frame's bottom. Control bar below: file name and summary left, Cài đặt and the primary action right.

**FORM:** Pick card "Dải phụ đề" chosen by the user on the decision page. seed:d8311d82e5e16006

**FINISH:** "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
