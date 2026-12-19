---
name: Logo design
description: Design a logo system for an app or system interactively. Always generate a five-version HTML preview outside the project, refine it with subagents, and get approval before writing any SVG. Use when the user asks to create, redesign or explore a logo, icon, mark, favicon or brand mark.
---

# Logo design

Design a logo system through a short, interactive process. The rules that matter:

1. **Generate the five-version HTML preview first**, before asking which version
   or direction the user wants.
2. **Keep the preview outside the project**, in a temporary directory.
3. **Review the rendered logos with subagents**, never in the main session.
4. **Get approval before writing any final SVG.**

## 1. Start the preview immediately

The preview is the first deliverable, not the reward for answering questions.
Do not ask which logo the user wants before it exists.

Ask, or infer from the repository:

- name and one-line purpose;
- audience and tone: technical, playful, premium, minimal, bold;
- existing colors, typography and brand assets;
- constraints: must work at 16 px, single color, dark background, no text;
- where it will appear: app icon, docs header, README, favicon, social preview;
- words, symbols or competitors to avoid.

When the user gives nothing, state the defaults you will use and build the first
preview in the same turn:

1. What is the product, in one sentence?
2. Who is it for?
3. Which tone: technical, playful, premium or minimal?
4. Any color, symbol or cliché to avoid?

Treat unanswered questions as assumptions, not blockers. The user reacts better
to five logos than to a questionnaire.

Concept directions from `references/concepts.md` are optional input: use them to
seed the sketches or to suggest a second round. Never wait for the user to pick a
direction before drawing.

## 2. Design five distinct versions

Always design exactly **five labeled versions**: `V1` to `V5`.

Each version must be genuinely different, not a color swap. Cover at least:

- one symbol-led mark;
- one monogram or letterform;
- one abstract or metaphorical mark;
- one negative-space or minimal mark;
- one wordmark-led or lockup-led direction.

For each version, include:

| Field | Content |
| --- | --- |
| Name | Short, memorable |
| Concept | The idea in one sentence |
| Geometry | Shapes, grid, strokes, proportions |
| Palette | Hex values and roles |
| Type | Wordmark font direction or "symbol only" |
| Small size | How it reads at 16–32 px |
| Risk | What could go wrong |

## 3. Build the preview outside the project

Write the preview to a temporary directory outside the repository, never into the
working tree or `.agents/`. Create a unique folder for the run, for example:

```text
<os-temp>/logo-preview-<project-slug>/logo-preview.html
```

Resolve `<os-temp>` from the environment (`os.tmpdir()`, `$TMPDIR`, `%TEMP%`) and
use a fresh folder per run. The project must stay clean; the preview is a working
artifact and is never committed.

Write a single, self-contained `logo-preview.html` and render it in a browser to
capture the logos for review. Do not present it to the user yet.

The preview must:

- show the five versions as labeled cards (`V1`–`V5`) with an inline SVG sketch
  for each one, clearly marked "concept sketch, not final artwork";
- show each mark on a light and a dark background;
- show a size strip at 16, 24, 32, 64 and 200 px, using CSS sizes on the same
  inline SVG;
- show the palette as hex swatches and the comparison fields (concept, geometry,
  type, risk);
- include the compact comparison table for quick scanning;
- be responsive, readable, and free of external fonts, scripts, images or CDNs;
- carry no project secrets, absolute paths or analytics.

Sketching the concepts inside the preview is expected. The boundaries are: the
preview is a working artifact, not the shipped logo, and no final
`logo.svg`/`logo-dark.svg`/`logo-mono.svg`/`favicon.svg` file is written before
approval. Use `references/preview.md` for the structure and a copyable skeleton.

## 4. Refine with subagents before presenting

The main session must not open or visually analyze the rendered logos. Some models
have a small per-session image budget, and image analysis consumes it. Delegate
every visual review to a subagent.

1. When a browser or screenshot tool is available, capture each card as an image
   in the same temporary folder: the full mark at 200 px and the small-size strip
   at 16–32 px (`v1-200.png`, `v1-32.png`, and so on).
2. Spawn one or more subagents and give them the image paths, the brief, and what
   to judge: distinctiveness, balance, geometry, palette contrast, clichés,
   trademark resemblance, and legibility at 16–32 px. Ask for a concrete
   refinement list, with revised SVG snippets when useful.
3. Apply the refinements in the main session: adjust geometry, spacing, contrast
   and details, replace weak versions, and keep the five versions distinct.
4. Re-render the preview and repeat the review with a fresh subagent. At least
   one refinement round must finish before the user sees the preview.
5. If the environment cannot rasterize the page, have a subagent read the HTML
   and inline SVGs and report the same checks. Say so when presenting.

Do not paste the images into the main conversation and do not describe them from
your own view. Work from the subagent's written findings.

## 5. Present and ask

Open the temporary `logo-preview.html` and ask:

- which version to build;
- whether to combine elements;
- whether to run another round.

If the browser cannot be opened, print the path and ask the user to open it. If
the user insists on skipping the comparison, still produce the reviewed
five-version preview and ask for a choice; never skip the step silently.

## 6. Build the SVG system

After approval, create:

| File | Purpose |
| --- | --- |
| `logo.svg` | Primary mark, light background |
| `logo-dark.svg` | Dark-background variant |
| `logo-mono.svg` | Single color, `currentColor` |
| `favicon.svg` | Square tile for 16–64 px |
| `logo-wordmark.svg` | Optional horizontal lockup |

The temporary preview stays outside the project. Offer to keep a record in the
repository or to refresh the preview with the approved assets; never write the
working preview into the project unless the user asks for it.

Rules:

- Use a square `viewBox` (64×64 or 24×24) with no fixed `width`/`height`.
- Build the mark from paths, not `<text>`.
- For a wordmark, convert letters to paths or document the exact font; never rely
  on an installed font.
- No embedded raster images, external references, scripts or filters that break
  at small sizes.
- Keep strokes consistent and align shapes to a grid. Use round caps and joins
  deliberately.
- Keep each file under ~10 KB and trim excessive decimals.
- Use `role="img"` and a meaningful `aria-label` only when the SVG is a
  standalone image. Decorative marks get an empty `alt`.
- Document the palette and the intended background for each variant.

## 7. Validate

Check the chosen mark:

- at 16, 24, 32, 64 and 200 px;
- in one color and in the full palette;
- on white, black, the primary color and a photo or gradient;
- with and without the wordmark;
- that it does not rely on color alone;
- that it is recognizable without text;
- that it is valid XML and opens in a browser;
- that it does not resemble an existing trademark you know of.

Render the validation sizes and have a subagent review those images; keep the
main session free of image analysis. If a variant fails at small sizes, simplify
the geometry rather than adding detail. A logo is not an illustration.

## 8. Integrate only when asked

- Replace the favicon and header mark.
- Add the mark to README files with light/dark `<picture>` variants.
- Add app-icon exports at the sizes the platform requires.
- Never overwrite an existing brand without approval.
- Never commit, push or tag unless the user asks.

## Boundaries

- Never ask which version the user wants before the five-version preview exists.
- Never write the preview into the project; use a temporary directory.
- Never analyze rendered logos in the main session; use a subagent.
- Never present a preview that skipped the subagent refinement round.
- Never skip the five-version comparison.
- Never trace or closely copy an existing trademark.
- Never ship a raster image or AI-generated bitmap as the final logo.
- Never embed text, fonts, secrets or absolute paths in the SVG.
- Never add a logo to a project without explicit approval.

## References

- `references/concepts.md` — concept starters and when to use each.
- `references/preview.md` — structure and skeleton for `logo-preview.html`.
- `references/svg-checklist.md` — technical checklist and snippets.
