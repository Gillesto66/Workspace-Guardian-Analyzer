---
name: Workspace Guardian
colors:
  surface: '#031427'
  surface-dim: '#031427'
  surface-bright: '#2a3a4f'
  surface-container-lowest: '#000f21'
  surface-container-low: '#0b1c30'
  surface-container: '#102034'
  surface-container-high: '#1b2b3f'
  surface-container-highest: '#26364a'
  on-surface: '#d3e4fe'
  on-surface-variant: '#c2c6d6'
  inverse-surface: '#d3e4fe'
  inverse-on-surface: '#213145'
  outline: '#8c909f'
  outline-variant: '#424754'
  surface-tint: '#adc6ff'
  primary: '#adc6ff'
  on-primary: '#002e6a'
  primary-container: '#4d8eff'
  on-primary-container: '#00285d'
  inverse-primary: '#005ac2'
  secondary: '#4edea3'
  on-secondary: '#003824'
  secondary-container: '#00a572'
  on-secondary-container: '#00311f'
  tertiary: '#ffb95f'
  on-tertiary: '#472a00'
  tertiary-container: '#ca8100'
  on-tertiary-container: '#3e2400'
  error: '#ffb4ab'
  on-error: '#690005'
  error-container: '#93000a'
  on-error-container: '#ffdad6'
  primary-fixed: '#d8e2ff'
  primary-fixed-dim: '#adc6ff'
  on-primary-fixed: '#001a42'
  on-primary-fixed-variant: '#004395'
  secondary-fixed: '#6ffbbe'
  secondary-fixed-dim: '#4edea3'
  on-secondary-fixed: '#002113'
  on-secondary-fixed-variant: '#005236'
  tertiary-fixed: '#ffddb8'
  tertiary-fixed-dim: '#ffb95f'
  on-tertiary-fixed: '#2a1700'
  on-tertiary-fixed-variant: '#653e00'
  background: '#031427'
  on-background: '#d3e4fe'
  surface-variant: '#26364a'
typography:
  display-lg:
    fontFamily: Geist
    fontSize: 48px
    fontWeight: '700'
    lineHeight: 56px
    letterSpacing: -0.02em
  headline-lg:
    fontFamily: Geist
    fontSize: 32px
    fontWeight: '600'
    lineHeight: 40px
    letterSpacing: -0.01em
  headline-lg-mobile:
    fontFamily: Geist
    fontSize: 24px
    fontWeight: '600'
    lineHeight: 32px
  headline-md:
    fontFamily: Geist
    fontSize: 24px
    fontWeight: '600'
    lineHeight: 32px
  body-lg:
    fontFamily: Geist
    fontSize: 16px
    fontWeight: '400'
    lineHeight: 24px
  body-md:
    fontFamily: Geist
    fontSize: 14px
    fontWeight: '400'
    lineHeight: 20px
  code-sm:
    fontFamily: JetBrains Mono
    fontSize: 12px
    fontWeight: '450'
    lineHeight: 18px
  label-caps:
    fontFamily: Geist
    fontSize: 11px
    fontWeight: '600'
    lineHeight: 16px
    letterSpacing: 0.05em
rounded:
  sm: 0.25rem
  DEFAULT: 0.5rem
  md: 0.75rem
  lg: 1rem
  xl: 1.5rem
  full: 9999px
spacing:
  base: 4px
  gutter: 16px
  margin-desktop: 32px
  margin-mobile: 16px
  container-max: 1440px
---

## Brand & Style

The design system is engineered for high-performance developer tools, prioritizing technical precision and cognitive clarity. It adopts a **Refined Minimalist** aesthetic, drawing inspiration from high-end desktop productivity suites. The brand personality is professional and authoritative, yet unobtrusive—acting as a silent, intelligent partner in the developer's workflow.

The visual language focuses on extreme structural discipline:
- **Functional Density:** Information is packed efficiently but remains legible through strict grid alignment.
- **Micro-interactions:** Motion should be swift (under 150ms) and purposeful, reinforcing a sense of high-performance software.
- **Glassmorphism Lite:** Used sparingly on elevated surfaces (modals, popovers) to maintain depth without distracting from the data.
- **Atmospheric Depth:** Depth is created through subtle border variations and tonal layering rather than heavy drop shadows.

## Colors

The palette is rooted in a "Deep Dark" anthracite foundation to reduce eye strain during long coding sessions. 

- **Primary (Electric Blue):** Reserved for primary actions, focus states, and active indicators. It represents intelligence and the "Guardian" aspect.
- **Semantic Accents:** Success (Emerald), Warning (Amber), and Danger (Red) are used exclusively for status reporting and data visualization. 
- **Neutral Hierarchy:** A range of slate grays defines the UI structure. Use higher contrast grays for text and lower contrast grays for borders and secondary icons.
- **Surface Strategy:** The background uses `#0D0D0F`, while nested containers and cards use `#161618` to create a logical "lift" from the base layer.

## Typography

This design system utilizes a dual-font strategy to balance modern interface aesthetics with technical utility.

- **Interface Font (Geist):** Used for all headlines, body copy, and primary UI labels. It offers a geometric, clean look that feels native to modern developer environments.
- **Data Font (JetBrains Mono):** Specifically utilized for file paths, sizes, timestamps, and terminal outputs. Its monospaced nature ensures that columns of data remain perfectly aligned in tables.
- **Scale:** High contrast is maintained between headers and body text. Small labels should use increased letter spacing and semi-bold weights to ensure legibility at 11px-12px.

## Layout & Spacing

The system follows a strict 4px grid system. All dimensions, padding, and margins must be multiples of 4.

- **Desktop Layout:** A sidebar-driven navigation model with a fixed left rail (width: 240px) and a fluid content area.
- **Grid:** A 12-column fluid grid for dashboard views. Hero metric cards should typically span 3 or 4 columns, while data tables should span the full 12 columns.
- **Padding:** Use "Generous Internal Spacing" (24px - 32px) for main content areas to prevent the UI from feeling cramped. For data-heavy components like tables, use "Compact Spacing" (8px - 12px) to maximize information density.
- **Breakpoints:** 
  - Mobile: < 768px (single column, hidden sidebar).
  - Tablet: 768px - 1024px (collapsed sidebar).
  - Desktop: > 1024px (permanent sidebar).

## Elevation & Depth

Depth in this design system is communicated through **Refined Borders** and **Tonal Layering** rather than traditional shadows.

- **Level 0 (Base):** `#0D0D0F`. The foundational canvas.
- **Level 1 (Card/Surface):** `#161618`. Used for content containers. These should have a `1px solid` border of `#2D2D30`.
- **Level 2 (Active/Hover):** When an element is focused or hovered, the border color shifts to the primary Electric Blue at 40% opacity.
- **Glassmorphism:** For overlays (modals and context menus), use a background of `rgba(22, 22, 24, 0.8)` with a `20px` backdrop-blur. This maintains context while providing a clear focus on the foreground task.
- **Shadows:** Use a single "Micro-Shadow" for floating elements: `0 4px 12px rgba(0, 0, 0, 0.5)`.

## Shapes

The shape language is "Softly Geometric." It avoids the clinical feel of sharp corners while maintaining a professional structure.

- **Standard Elements:** Buttons, inputs, and small cards use a **8px (rounded)** radius.
- **Large Containers:** Hero cards and main dashboard panels use a **16px (rounded-xl)** radius to anchor the layout.
- **Badges/Chips:** Use a fully rounded pill-shape (999px) for status indicators to contrast against the rectangular grid.
- **Borders:** Always use `1px` stroke width. Never use `2px` or greater as it diminishes the "precision" feel of the tool.

## Components

- **Buttons:** 
  - *Primary:* Solid Electric Blue with white text. 
  - *Secondary:* Ghost style with `#2D2D30` border.
  - *Size:* 32px height for compact UI, 40px for primary actions.
- **Hero Metric Cards:** Large display typography for numbers. Include a subtle sparkline or a percentage change indicator in the top right.
- **Data Tables:** Use subtle horizontal dividers (`1px solid #1F1F22`). No vertical dividers. The header row should be in `label-caps` typography with a slightly darker background.
- **Status Badges:** Small dots paired with text. For example, a green dot for "Safe" or a pulsing amber dot for "Scanning."
- **Progress Indicators:** Thin (4px) bars with a subtle glow effect (`box-shadow: 0 0 8px primary_color_hex`) to show scan completion.
- **Input Fields:** Darker background than the card they sit on. Active state is marked by an Electric Blue border and a very subtle inner glow.
- **Collapsible Sections:** Use a simple chevron-right icon that rotates 90 degrees. Avoid heavy background changes on expansion; use vertical indenting to show hierarchy instead.