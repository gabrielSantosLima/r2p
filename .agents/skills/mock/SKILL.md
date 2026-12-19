---
name: Mock
description: Build a standalone HTML/CSS/JS mock of an application in docs/mock, with working interactions and fake data. Use when the user asks to mock, prototype or visualize an app, screen, flow or UI.
---

# Mock

Create a runnable application mock in `docs/mock/`. It is a design prototype, not
production code: static files, fake data and working interactions.

## 1. Ask about gitignore first

Before writing any file, ask:

> Should `docs/mock/` be added to `.gitignore`? Default: no, keep it tracked.

- **No** (default): leave `.gitignore` unchanged.
- **Yes**: add exactly `docs/mock/` and mention it in the final report.
- Never add broad patterns or ignore files outside `docs/mock/`.

Then ask, in one round:

1. What should be mocked: an app, a screen, a flow or a specific component?
2. Which device: desktop, mobile or responsive?
3. Which interactions must work: navigation, filters, forms, modals, tabs?
4. Should it use a real project style, `docs/design/DESIGN_SYSTEM.md`, or a new
   visual direction?
5. Is there real content, or should the mock use clearly fake sample data?

## 2. Read the project

Read `AGENTS.md`, `README.md`, existing styles, components and routes. If
`docs/design/DESIGN_SYSTEM.md` exists, follow its tokens and component rules. If it
does not exist and the user wants a new visual direction, propose three quick
directions before building the full mock.

Never invent product requirements silently. State assumptions.

## 3. Plan the mock

List the screens or views, the main states and the interactions before coding:

- happy path, empty, loading and error states;
- desktop and mobile behavior;
- which controls work and what they do;
- what data is fake and where it lives.

Prefer one `index.html` with hash or view switching plus shared `styles.css` and
`app.js`. Split into multiple pages only when the flow requires it.

## 4. Build in docs/mock

```text
docs/mock/
  index.html
  styles.css
  app.js
  README.md
```

Optional: `assets/` for local images or icons, `data.json` for fake data.

Requirements:

- self-contained: no build step, backend, CDN, remote fonts or analytics;
- use the project design system when one exists;
- responsive, keyboard accessible and free of console errors;
- every visible control does something, or is visibly disabled with a reason;
- fake data must be labeled as sample data, never real users or secrets;
- no real API calls unless the user explicitly asks for a local stub;
- no secrets, tokens, absolute paths or private data in the files.

## 5. Make the interactions real

Implement the behavior the user asked for:

- navigation and active states;
- tabs and view switching;
- filters and search over local data;
- forms with validation and success/error states;
- modals, drawers and confirmation dialogs;
- loading, empty and error states;
- `localStorage` only for mock state that should survive a reload.

Use plain HTML, CSS and JavaScript unless the project already has a runtime that
the mock must match. Avoid importing the application's production code.

## 6. Preview and review

Open `docs/mock/index.html` in the browser and check the console. Test the main
flow, keyboard focus and responsive widths.

If visual judgment is needed, capture screenshots and delegate the review to a
subagent; never analyze images in the main session.

## 7. Write docs/mock/README.md

Document:

- what is mocked and what is out of scope;
- how to open it;
- which interactions work;
- where the fake data lives;
- known limitations and assumptions;
- whether it follows `docs/design/DESIGN_SYSTEM.md`.

## Boundaries

- Never modify application code or production routes for the mock.
- Never call real APIs, send data or use credentials.
- Never present the mock as a finished product.
- Never overwrite an existing `docs/mock/` without approval.
- Never edit `.gitignore` unless the user chose to ignore `docs/mock/`.
- Never commit, push or tag unless the user asks.
