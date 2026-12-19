# Design system preview

The preview is the comparison artifact. It must show at least three directions
before the final system is written.

## Files

```text
docs/design/preview/
  index.html   version switcher, component sections, light/dark surfaces
  styles.css   tokens and components for every direction
  app.js       version switching, theme switching, copy buttons
```

Keep the preview self-contained. No build step, backend, CDN, remote fonts,
analytics or real user data.

## Required sections

1. Direction selector: `V1`, `V2`, `V3`, with name, concept and risk.
2. Color tokens as swatches with hex values and roles.
3. Type scale: display, heading, body, caption, code.
4. Buttons: primary, secondary, ghost, destructive, disabled, loading.
5. Inputs: text, select, checkbox, radio, error and focus states.
6. Surfaces: card, panel, alert, badge, table and code block.
7. Navigation and one realistic page composition.
8. Spacing, radius, border and shadow samples.
9. Light and dark surfaces for every component.

## Review flow

1. Build all directions first.
2. Open the preview in a browser and check the console.
3. Test keyboard focus, responsive widths and reduced motion.
4. Capture screenshots if needed and delegate the visual review to a subagent.
5. Ask which direction to build, combine or revise.
6. Keep only the chosen direction in the final preview, or keep the comparison
   behind a clearly labeled archive section.
