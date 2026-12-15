---
name: "ASTER Billing"
description: "Light-mode, high-clarity desktop and web billing design system for ASTER, pairing royal violet brand accents with cool lavender-gray surfaces and tabular precision."
---

## Overview

ASTER Billing is a Rust-based commercial and pharmacy billing, inventory, and GST accounting application built for speed, legibility, and zero-ambiguity data entry. The interface balances **Corporate / Modern** clarity with tactile restraint: crisp `#FFFFFF` work surfaces sit over a cool `#F6F5F9` lavender-tinted canvas, anchored by a deep royal violet (`#5B418B`) primary action color and high-contrast ink (`#2B2734`).

The system is designed for bookkeepers, billing clerks, and store administrators who spend hours creating sales invoices, reconciling purchase entries, and reviewing GST reports. Every surface prioritizes scannable hierarchy, keyboard-first workflows, and calm, distraction-free contrast.

## Colors

ASTER uses a **light-first** palette derived from its native desktop theme, with a full **dark mode** companion for low-light environments. Brand purple (`#5B418B`) is reserved for primary actions, active navigation states, and focus rings; semantic status colors (`success`, `warning`, `error`) pair tinted containers with high-contrast text and icons so color is never the sole signal.

```yaml
colors:
  brand-purple: "#5B418B"
  brand-purple-deep: "#4A3278"
  brand-purple-soft: "#AA98D0"
  success: "#2D925E"
  on-success: "#191919"
  success-container: "#E8F5EE"
  on-success-container: "#266E48"
  warning: "#A66808"
  on-warning: "#FFFFFF"
  warning-container: "#FEF3DC"
  on-warning-container: "#6E4304"
  light:
    primary: "#5B418B"
    on-primary: "#FFFFFF"
    primary-container: "#F1EDF8"
    on-primary-container: "#3B2069"
    secondary: "#655978"
    on-secondary: "#FFFFFF"
    secondary-container: "#E9D9FF"
    on-secondary-container: "#352B48"
    tertiary: "#725C11"
    on-tertiary: "#FFFFFF"
    tertiary-container: "#FFEFCC"
    on-tertiary-container: "#4F3E00"
    error: "#B03A3A"
    on-error: "#FFFFFF"
    error-container: "#FDF0F0"
    on-error-container: "#8C2626"
    background: "#F6F5F9"
    on-background: "#2B2734"
    surface: "#FFFFFF"
    surface-dim: "#EAE7F0"
    surface-bright: "#FFFFFF"
    surface-container-lowest: "#FFFFFF"
    surface-container-low: "#FAF9FC"
    surface-container: "#F6F5F9"
    surface-container-high: "#F1EDF8"
    surface-container-highest: "#E7DFF1"
    on-surface: "#2B2734"
    surface-variant: "#F1EDF8"
    on-surface-variant: "#645E6F"
    outline: "#7F788B"
    outline-variant: "#E2DFE8"
    inverse-surface: "#2B2734"
    inverse-on-surface: "#F6F5F9"
    inverse-primary: "#D4BBFF"
  dark:
    primary: "#D4BBFF"
    on-primary: "#3B2069"
    primary-container: "#5B418B"
    on-primary-container: "#F1EDF8"
    secondary: "#CFC0E5"
    on-secondary: "#352B48"
    secondary-container: "#4F4462"
    on-secondary-container: "#E9D9FF"
    tertiary: "#E2C470"
    on-tertiary: "#3D2F00"
    tertiary-container: "#725C11"
    on-tertiary-container: "#FFEFCC"
    error: "#FFB4AB"
    on-error: "#690005"
    error-container: "#93000A"
    on-error-container: "#FFDAD6"
    background: "#15111E"
    on-background: "#E7DFF1"
    surface: "#1D1A26"
    surface-dim: "#15111E"
    surface-bright: "#3B3745"
    surface-container-lowest: "#100C18"
    surface-container-low: "#1D1A26"
    surface-container: "#211E2A"
    surface-container-high: "#2C2835"
    surface-container-highest: "#373340"
    on-surface: "#E7DFF1"
    surface-variant: "#322E3C"
    on-surface-variant: "#CBC4D1"
    outline: "#958E9B"
    outline-variant: "#4A4550"
    inverse-surface: "#E7DFF1"
    inverse-on-surface: "#2B2734"
    inverse-primary: "#5B418B"
```

## Typography

ASTER's native desktop build uses `Segoe UI` and `Segoe UI Bold`. For cross-platform web rendering via Google Fonts, **Red Hat Text** anchors display totals and page headings with geometric authority, **Instrument Sans** handles dense forms, navigation, and table cells with open counters, and **Red Hat Mono** formats invoice numbers, HSN/SAC codes, GST rates, and currency totals (`₹`) with strict tabular alignment.

```yaml
typography:
  display-lg:
    fontFamily: "Red Hat Text"
    fontSize: 36px
    fontWeight: 700
    lineHeight: 44px
    letterSpacing: -0.5px
  display-lg-mobile:
    fontFamily: "Red Hat Text"
    fontSize: 28px
    fontWeight: 700
    lineHeight: 34px
    letterSpacing: -0.25px
  headline-lg:
    fontFamily: "Red Hat Text"
    fontSize: 26px
    fontWeight: 700
    lineHeight: 32px
    letterSpacing: -0.25px
  headline-md:
    fontFamily: "Red Hat Text"
    fontSize: 20px
    fontWeight: 600
    lineHeight: 26px
    letterSpacing: -0.1px
  title-md:
    fontFamily: "Red Hat Text"
    fontSize: 16px
    fontWeight: 600
    lineHeight: 22px
    letterSpacing: 0px
  body-md:
    fontFamily: "Instrument Sans"
    fontSize: 14px
    fontWeight: 400
    lineHeight: 20px
    letterSpacing: 0px
  body-sm:
    fontFamily: "Instrument Sans"
    fontSize: 12px
    fontWeight: 400
    lineHeight: 18px
    letterSpacing: 0px
  label-lg:
    fontFamily: "Instrument Sans"
    fontSize: 14px
    fontWeight: 600
    lineHeight: 20px
    letterSpacing: 0.1px
  label-sm:
    fontFamily: "Instrument Sans"
    fontSize: 11px
    fontWeight: 600
    lineHeight: 16px
    letterSpacing: 0.6px
  mono-md:
    fontFamily: "Red Hat Mono"
    fontSize: 13px
    fontWeight: 500
    lineHeight: 18px
    letterSpacing: 0px
```

## Layout & Spacing

The workspace shell uses a fixed **56px** top bar, a collapsible left navigation rail (**240px** expanded / **64px** collapsed), a **30px** bottom status bar, and a fluid main canvas capped at **1400px** max width. Transactional views such as Sales Invoice and Purchase Entry split into a primary line-item grid paired with a **320px** summary rail at viewports `>= 960px`, collapsing to a single vertical stack on narrower screens.

ASTER supports both **comfortable** (default: 34px field height, 60px invoice rows, 16px gaps) and **compact** density modes for high-volume billing. All spacing derives from a **4px** base unit.

```yaml
spacing:
  gutter-xs: 4px
  gutter-sm: 8px
  gutter-md: 16px
  gutter-lg: 24px
  gutter-xl: 32px
  section: 24px
  page-margin: 24px
```

## Elevation & Depth

ASTER relies on **tonal layering** and **crisp 1px low-contrast outlines** (`outline-variant` `#E2DFE8` in light mode) rather than heavy drop shadows. Elevated white cards (`surface`) sit cleanly on the `#F6F5F9` background (`background`), while table headers and inset panels use `surface-container-low` (`#FAF9FC`). Subtle ambient shadows (`0 4px 16px rgba(43, 39, 52, 0.08)`) are reserved strictly for floating overlays: autocomplete dropdowns, modals, and toast notifications.

## Shapes

Corner radii are disciplined and utilitarian: **8px** (`DEFAULT`) is the workhorse radius across buttons, form inputs, table containers, and cards; **12px** (`md`) softens modal dialogs and authentication cards; **4px** (`sm`) is used for compact inline badges and checkboxes; and **9999px** (`full`) is reserved for status pills and user avatars.

The existing dashboard card frame retains a 12px radius to preserve its established layout; shared cards on every other screen use the 8px default radius.

```yaml
rounded:
  sm: 4px
  DEFAULT: 8px
  md: 12px
  lg: 16px
  full: 9999px
```

## Motion & Micro-interaction

Motion is crisp, purposeful, and honours ASTER's `reduced_motion` preference (collapsing all durations to `0ms` when enabled). Interactive hover and focus transitions land in **140ms** (`state-change`), matching the native `0.14s` feel. Page and section reveals ease out smoothly over **280ms** (`surface-enter`), while row removals and closing overlays exit cleanly in **200ms** (`surface-exit`). Nothing loops or bounces purely for decoration.

```yaml
motion:
  state-change:
    duration: 140ms
    delay: 0ms
    timingFunction: ease-out
  surface-enter:
    duration: 280ms
    delay: 0ms
    timingFunction: cubic-bezier(0.2, 0, 0, 1)
  surface-exit:
    duration: 200ms
    delay: 0ms
    timingFunction: cubic-bezier(0.3, 0, 1, 1)
```

## Voice & Content Strategy

- **Tone of voice:** Direct, dependable, and plain-spoken. Confirmations are factual (`"Invoice saved successfully"`), and errors state what went wrong and what to fix (`"Quantity must be greater than zero"`).
- **Capitalisation:** Sentence case for all page titles, form labels, buttons, and table headers (`"Sales invoice"`, `"Company settings"`, `"Products and medicines"`). Uppercase with wide tracking (`0.6px`) is used only for sidebar group headers (`WORKSPACE`, `MASTERS`, `TRANSACTIONS`, `ACCOUNTS & REPORTS`, `SYSTEM`).
- **Terminology:** Use consistent Indian GST and inventory terms throughout: `Customer`, `Supplier`, `Product / Medicine`, `HSN`, `GST %`, `CGST / SGST / IGST`, `Financial Year (FY)`, and `Rate`.
- **Button and action labels:** Start with a clear verb naming the outcome (`"Save invoice"`, `"Export PDF"`, `"Add line"`, `"Sign in"`). Avoid vague labels like `"OK"` or `"Submit"`.
- **Numbers, dates, and units:** Format currency in INR (`₹`) with two decimal places (`₹1,240.00`), dates as `DD/MM/YYYY`, and financial years as `FY 2025-26`.

## Components

Component implementations live as individual HTML sticker sheet files in
`components/`. Each file contains the canonical, styled HTML components with
`<!-- COMPONENT: name -->` comment markers. Read each file before use.

- **Button** → `@components/button.html` — `button-primary`, `button-icon`, `button-with-icon`
- **Card** → `@components/card.html` — `card-elevated`, `card-action`, `card-interactive`, `card-interactive-2`
- **Input Field** → `@components/input-field.html` — `input-field-text`, `input-field-icon`
- **Table** → `@components/table.html` — `table-standard`, `table-interactive`, `table-selectable`
- **Typography** → `@components/typography.html` — `typography-display`, `typography-body`, `typography-label`
