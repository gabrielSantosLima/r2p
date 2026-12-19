---
name: Design system
description: Create a project design system in docs/design/DESIGN_SYSTEM.md and an HTML/CSS/JS preview, presenting at least three component directions before building the chosen system. Use when the user asks for a design system, visual language, UI kit, tokens or component guidelines.
---

# Design system

Build a project-specific design system and a working preview. Do not jump to one
final look: present at least three genuinely different component directions first.

## 1. Ask about gitignore first

Before writing any file, ask:

> Should `docs/design/` be added to `.gitignore`? Default: no, keep it tracked.

- **No** (default): leave `.gitignore` unchanged.
- **Yes**: add exactly `docs/design/` and mention it in the final report.
- Never add broad patterns or ignore files outside `docs/design/`.

Ask the remaining questions in the same round when possible: product and audience,
existing brand constraints, light/dark support, target platforms, and whether the
project already has tokens, fonts or components.

## 2. Read the project

Read `AGENTS.md`, `README.md`, package files, existing styles and tokens, the
current components, brand assets and fonts. Use the real product language and
content in the preview.

If `docs/design/DESIGN_SYSTEM.md` already exists, do not overwrite it. Ask whether
to extend, replace or start a separate version.

## 3. Present at least three minimal directions

Create the preview at:

```text
docs/design/preview/
  index.html
  styles.css
  app.js
```

One page with a version switcher (`V1`, `V2`, `V3`) and a minimal component set:
color tokens, type scale, primary/secondary/ghost/destructive buttons, inputs,
select, checkbox, card, badge, alert, table, code block, navigation, and spacing,
radius and shadow samples. Include light and dark surfaces.

Each direction must be genuinely different, not a color swap:

| Field | Content |
| --- | --- |
| Name | Short and memorable |
| Concept | One sentence |
| Palette | Hex values and roles |
| Typography | Families, scale and weight |
| Shape | Radius, borders and shadows |
| Motion | Duration and easing |
| Risk | What could go wrong |

The preview must be self-contained HTML, CSS and JavaScript: no build step, no
backend, no CDN, no external fonts or images. Use system fonts or fonts already in
the project. Keep it accessible and responsive.

Open the preview in the browser and ask which direction to build, combine or
revise. Do not write the final design system before approval.

If you need to judge screenshots, delegate the image review to a subagent; never
analyze images in the main session.

## 4. Build the chosen system

After approval, update the preview to the chosen direction and write
`docs/design/DESIGN_SYSTEM.md` using `references/design-system-template.md`.

The document must include:

- principles and brand intent;
- color, typography, spacing, radius, border, shadow and motion tokens;
- component anatomy, variants and states, including focus, disabled and error;
- accessibility rules and contrast notes;
- do and do-not examples;
- code snippets for the project's actual stack;
- a short changelog and ownership note.

Keep the preview as living documentation. Link it from the document and, only when
asked, from `README.md` or the docs site.

## 5. Validate

- Open the preview in a browser and check the console.
- Test both themes, keyboard focus, responsive widths and reduced motion.
- Confirm components use tokens instead of hardcoded values.
- Check contrast and touch target sizes.
- Run the project's declared checks when the preview lives inside a checked app.

## Boundaries

- Never overwrite an existing design system without explicit approval.
- Never add external dependencies, CDNs, analytics or remote fonts to the preview.
- Never invent brand research, accessibility claims or product requirements.
- Never edit `.gitignore` unless the user chose to ignore `docs/design/`.
- Never commit, push or tag unless the user asks.

## References

- `references/design-system-template.md` — structure for the final document.
- `references/preview.md` — preview folder, component checklist and review flow.
