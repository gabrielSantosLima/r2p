# DESIGN_SYSTEM.md template

Use this structure and replace every placeholder with project-specific decisions.

```markdown
# <Project> design system

Short purpose, audience and scope. Link to the live preview.

## Principles

- Three to five rules that decide trade-offs.
- What the system optimizes for and what it refuses to do.

## Brand

Voice, imagery, iconography and logo usage. Keep it short.

## Tokens

### Color

| Token | Value | Role |
| --- | --- | --- |
| `--color-bg` | `#...` | Page background |
| `--color-surface` | `#...` | Cards and panels |
| `--color-text` | `#...` | Primary text |
| `--color-accent` | `#...` | Actions and links |
| `--color-danger` | `#...` | Destructive and error |

Document light and dark values, contrast pairs and semantic states.

### Typography

| Token | Family | Size | Line height | Weight |
| --- | --- | --- | --- | --- |
| `--font-sans` | ... | — | — | — |
| `--text-body` | ... | 16px | 1.6 | 400 |
| `--text-heading` | ... | 32px | 1.15 | 700 |

### Spacing, radius, border, shadow, motion

Use a small numeric scale. State the base unit and the allowed exceptions.

## Components

For each component: purpose, anatomy, variants, states, accessibility, code.

### Button

- Variants: primary, secondary, ghost, destructive.
- States: default, hover, active, focus-visible, disabled, loading.
- Minimum target: 44×44 px on touch surfaces.
- Do not use color alone to communicate state.

Repeat for inputs, cards, alerts, tables, navigation, dialogs and any project
specific component.

## Patterns

Page headers, forms, empty states, errors, loading, tables and navigation.

## Accessibility

- Contrast pairs and minimum ratios.
- Focus treatment and keyboard order.
- Reduced motion and zoom behavior.
- Known limitations.

## Do and do not

Two short columns with concrete examples.

## Code

Show the token file and one component example in the project's actual stack.

## Changelog

| Date | Change | Owner |
| --- | --- | --- |
```

Keep the document specific. Avoid lorem ipsum, generic SaaS advice and unverified
claims.
