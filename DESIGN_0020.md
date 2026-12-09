# DESIGN.md — DeepSeek Harness Web UI

This document is a **standalone reconstruction specification** for the DeepSeek Harness Web UI at commit `f3803c96974ad4a94195fb97e5c637e9c2a3afe3` (`0.2.2-alpha.2`).

A reader must be able to reproduce the visual system without reading the original repository. Source links are kept only in the final **Evidence map**.

> Use a neutral bluish light/dark canvas, system UI typography, compact 28–36px controls, 4/8/12/16/20/28px rounded geometry with `superellipse(1.5)` smoothing, 0.5px neutral hairlines, and soft multi-layer elevation. Keep the main conversation column between 680 and 920px, let the composer extend 32px wider, use DeepSeek blue only for interactive/business states and links, keep ordinary controls neutral, reserve Montserrat for explicit brand text, and avoid decorative gradients, oversized cards, thick borders, arbitrary radii, or feature-local theme colors.

---

## 1. Visual character

The interface is a dense productivity surface rather than a card-dashboard layout.

The hierarchy is created primarily by:

1. **surface tone**
2. **text contrast**
3. **0.5px hairlines**
4. **small changes in radius**
5. **soft elevation only when an element floats above the page**

Large decorative backgrounds, strong drop shadows, large typography, and saturated color blocks are not part of the ordinary application shell.

The UI is mostly neutral. Blue denotes interactive/business state, links, selection, focus, and the primary circular send action. Green, amber, red, and violet are reserved for semantic state.

---

# 2. Color system

## 2.1 Core light/dark palette

Use these values directly when reproducing the system.

| Role | Light | Dark |
| --- | --- | --- |
| Page canvas | `#FFFFFF` | `#151517` |
| Surface layer 1 | `#FFFFFF` | `#232324` |
| Surface layer 2 | `#FFFFFF` | `#2C2C2E` |
| Surface layer 3 | `#FFFFFF` | `#353638` |
| Sidebar | `#F9FAFB` | `#1B1B1C` |
| Primary text | `#0F1115` | `#F9FAFB` |
| Secondary text | `#61666B` | `#CFD3D6` |
| Tertiary text | `#81858C` | `#ADB2B8` |
| Caption / placeholder | `#ADB2B8` | `#81858C` |
| Disabled/dim text | `#E1E5EE` | `#43454A` |
| Blue action / link / focus | `#4176E6` | `#7AAAFF` |
| Primary button fill | `#0F1115` | `#F9FAFB` |
| Primary button text | `#FFFFFF` | `#0F1115` |
| User bubble | `#EDF3FE` | `#2C2C2E` |
| User bubble highlight | `#D3E2FF` | `#43454A` |
| Composer/input surface | `#FFFFFF` | `#2C2C2E` |
| Compact selector fill | `#F5F6F7` | `#353638` |
| Sidebar active item | `#EBEEF2` | `#43454A` |
| Sidebar active accent | `#E4EDFD` | `#353638` |
| Code block | `#F9FAFB` | `#1B1B1C` |
| Toast | `#353638` | `#43454A` |
| Toast text | `#FFFFFF` | `#FFFFFF` |
| Tooltip | `#2C2C2E` | `#43454A` |

### Interaction overlays

| State | Light | Dark |
| --- | --- | --- |
| Hover | `rgba(38, 49, 72, 0.06)` | `rgba(255, 255, 255, 0.08)` |
| Active / pressed | `rgba(38, 49, 72, 0.10)` | `rgba(255, 255, 255, 0.14)` |
| Strong hover | `rgba(38, 49, 72, 0.14)` | `rgba(255, 255, 255, 0.24)` |
| Danger hover | `rgba(236, 19, 19, 0.05)` | `rgba(242, 90, 90, 0.15)` |

### Neutral borders

Neutral borders are thin. Do not use a normal 1px neutral border for ordinary controls/cards.

| Strength | Light | Dark |
| --- | --- | --- |
| L1 | `rgba(0, 0, 0, 0.04)` | `rgba(255, 255, 255, 0.06)` |
| L2 | `rgba(0, 0, 0, 0.10)` | `rgba(255, 255, 255, 0.12)` |
| L3 | `rgba(0, 0, 0, 0.12)` | `rgba(255, 255, 255, 0.16)` |
| L4 | `rgba(0, 0, 0, 0.16)` | `rgba(255, 255, 255, 0.20)` |

**Default neutral border thickness: `0.5px`.**

Use 1px only for deliberate dashed affordances or semantic state borders.

## 2.2 Semantic colors

| State | Light | Dark |
| --- | --- | --- |
| Business / selected / focus | `#4176E6` | `#7AAAFF` |
| Success | `#22C55E` | `#22C55E` |
| Success secondary | `#4ED17E` | `#4ED17E` |
| Warning | `#F59E0B` | `#F59E0B` |
| Warning secondary | `#F7AD31` | `#F7AD31` |
| Error | `#EC1313` | `#F25A5A` |
| Done / completed special state | `#7C3AED` | `#A78BFA` |
| Idle | `#D4D4D4` | `#545557` |

Do not replace semantic state colors with the blue accent.

## 2.3 Menus and translucent surfaces

Normal menu material:

- Light: `rgba(248, 249, 250, 0.58)`
- Dark: `rgba(67, 69, 74, 0.45)`
- Backdrop filter: `blur(40px) saturate(150%)`

Sticky menu group headings are more opaque:

- Light: `rgba(248, 249, 250, 0.94)`
- Dark: `rgba(48, 49, 54, 0.94)`

On macOS, overlays that do not have the dedicated opaque menu backing use the 94%-opaque values instead of the translucent material.

Blocking modal masks remain dark translucent overlays **without background blur**.

## 2.4 Color rules

- New feature UI: **0 arbitrary hardcoded palette colors**.
- A view may contain multiple semantic colors if multiple states are represented.
- Do not force a “single accent per page” rule.
- Ordinary buttons and navigation remain neutral unless state or action semantics require color.
- Blue is the main interaction color, not a decorative background color.
- Light/dark switching changes the semantic value, not the component structure.

---

# 3. Typography

## 3.1 Interface font

Use this system stack for ordinary interface and conversation text:

```css
font-family:
  -apple-system,
  BlinkMacSystemFont,
  "Segoe UI",
  "PingFang SC",
  "Hiragino Sans GB",
  "Microsoft YaHei",
  "Helvetica Neue",
  Helvetica,
  Arial,
  sans-serif;
```

Default content size: **14px**.

The user-adjustable text range in the application is **10–22px**. When reproducing the default visual appearance, use 14px.

## 3.2 Code font

```css
font-family:
  "SF Mono",
  "JetBrains Mono",
  "Fira Code",
  Consolas,
  "Liberation Mono",
  Menlo,
  Courier,
  "PingFang SC",
  "Microsoft YaHei";
```

Do **not** add a bare `monospace` fallback after this stack.

Default code-block size: **11px**.

Default inline-code size: **12px**.

Application code-size setting range: **10–16px**.

Terminal size is independent:

- default: **13px**
- range: **10–20px**

## 3.3 Brand font

Explicit brand text may use **Montserrat**.

Available weights:

- 300
- 400
- 500

Do not use Montserrat for ordinary UI labels, buttons, menus, conversation text, settings, or code.

**Brand-font budget for ordinary UI: 0 roles per view.**

## 3.4 Default type scale

At the default 14px content setting:

| Role | Weight | Size | Line-height |
| --- | ---: | ---: | ---: |
| Markdown H1 | 700 | 21px | 30px |
| Markdown H2 | 700 | 19px | 28px |
| Markdown H3 | 700 | 18px | 26px |
| Markdown H4 | 600 | 14px | 24px |
| Body / Markdown | 400 | 14px | 24px |
| Strong body | 600 | 14px | 24px |
| Table body | 400 | 13px | 22px |
| Table header | 500 | 13px | 22px |
| Small text | 400 | 12px | 20px |
| Inline code | 400 | 12px | 19px |
| Code block | 400 | 11px | 19px |
| User bubble | 400 | 14px | 22px |
| Composer draft | 400 | 14px | 24px |
| Standard button | 400 | 14px | 22px |
| Compact button | 400 | 12px | 18px |
| Conversation tab | 500 | 13px | 16px |

There is no global uppercase or wide-letter-spacing display style. Keep casing natural.

---

# 4. Radius and shape system

Use this six-step radius scale:

| Radius | Use |
| ---: | --- |
| 4px | Tiny details, keycaps, inline-code details |
| 8px | Compact H20–28 controls |
| 12px | Standard H32–40 controls, single-line cells |
| 16px | Large controls, grouped content, code/diff/preview cards, normal menus |
| 20px | Independent content cards, user message bubbles |
| 28px | Composer, dialogs, major floating/enclosing panels |

Do not invent intermediate ordinary radii such as 10, 14, 18, or 24px merely to “fit” a component.

## 4.1 Corner curve

Where supported:

```css
corner-shape: superellipse(1.5);
```

Apply it to rounded elements and their `::before` / `::after` shapes.

This produces a curve between a circular corner and a squircle.

## 4.2 Circles and pills

True circles and explicit capsules opt out of superellipse shaping.

Use:

```css
border-radius: 50%;
corner-shape: round;
```

or an intentionally oversized pill radius with `corner-shape: round`.

Do not turn every compact button into a capsule.

## 4.3 State consistency

A control uses **one radius tier** across:

- rest
- hover
- active
- selected
- focus
- disabled
- loading

State changes must not alter radius.

## 4.4 Nested radii

Three cases:

1. **Concentric inset**  
   Inner radius = outer radius − inset.

2. **Flush child against outer edge**  
   Outer container owns the visible corner. Clip the child to the parent contour.

3. **Independent child card inside another surface**  
   Select the child radius by its semantic role. Do not mechanically subtract parent padding.

---

# 5. Elevation

Elevation is subtle and uses a hairline plus two soft shadow layers.

## 5.1 Base stroke

Default elevated-surface hairline:

```css
0 0 0 0.5px <stroke-color>
```

Typical stroke color:

- Light: L4 = `rgba(0, 0, 0, 0.16)`
- Dark: L4 = `rgba(255, 255, 255, 0.20)`

Individual surfaces may intentionally use a lighter stroke, such as L2 for the composer or L3 for dark menus.

## 5.2 Elevation levels

### Panel

```css
box-shadow:
  0 0 0 0.5px <stroke>,
  0 3px 8px rgba(0, 0, 0, 0.03),
  0 0 16px rgba(0, 0, 0, 0.02);
```

### Prominent

```css
box-shadow:
  0 0 0 0.5px <stroke>,
  0 3px 8px rgba(0, 0, 0, 0.04),
  0 0 20px rgba(0, 0, 0, 0.05);
```

### Soft

Used by the composer.

```css
box-shadow:
  0 0 0 0.5px <stroke>,
  0 4px 16px rgba(0, 0, 0, 0.03),
  0 0 24px rgba(0, 0, 0, 0.03);
```

## 5.3 Rules

An elevated neutral surface uses:

- `border: 0`
- exactly **one** elevation recipe

Do not put a neutral real border on top of the elevation hairline.

Flat cards may use a 0.5px real border instead of elevation.

---

# 6. Focus

Default keyboard focus ring:

- width: **2px**
- color: light `#4176E6`
- color: dark `#7AAAFF`

Dense tables and toolbars may use 1px.

Pointer interaction suppresses the visible ring for non-editable controls, but editable controls retain click-focus feedback.

Do not remove keyboard focus treatment from interactive controls.

---

# 7. Application shell

The application is a three-column shell:

```text
[left sidebar] [main content] [right panel]
```

## 7.1 Left sidebar

- width range: **264–420px**
- default: **280px**
- collapsed browser rail: **56px**
- automatically collapses below **1024px**
- background:
  - light `#F9FAFB`
  - dark `#1B1B1C`

When the right panel opens in constrained space, the sidebar may collapse to preserve the center.

## 7.2 Main content

The shell tries to preserve at least **400px** for the center content.

The conversation itself uses a narrower centered reading axis described below.

## 7.3 Right panel

- first open: **45% of viewport**
- remembered afterward in pixels
- maximum: **70% of viewport**
- may shrink as low as **300px** before it is closed to preserve the center
- resize dragging is direct and should not lag behind the pointer

## 7.4 Desktop chrome

macOS desktop:

- top chrome clearance: **48px**

Overlay surfaces add an additional **20px** top inset relative to the frame chrome.

Dialogs retain at least **24px** viewport margin.

---

# 8. Conversation layout

The conversation uses a single shared horizontal width axis.

## 8.1 Main reading width

```css
width: clamp(680px, 64% of conversation column, 920px);
```

Therefore:

- minimum: **680px**
- maximum: **920px**
- fluid target: **64%** of the available conversation column

Do not give the transcript and composer unrelated widths.

## 8.2 Composer width

Composer maximum width:

```text
conversation content width + 32px
```

So at the normal extrema:

- minimum composer width: **712px**
- maximum composer width: **952px**

Horizontal side clearance outside the composer:

- **16px**

Dock inset used by related cards:

- **8px**

## 8.3 Embedded conversation

For embedded occurrences:

- content width: `min(100% - 32px, 920px)`
- composer width: `min(100% - 16px, 952px)`
- side clearance: **8px**

## 8.4 Conversation header

Normal tabbed conversation header:

- minimum height: **76px**
- padding: **10px 28px 0 20px**
- bottom separator: **0.5px**
- title-cluster internal gap: **10px**
- header action gap: **8px**
- utility gap: **8px**
- utility separation from title cluster: **20px**
- view-tab horizontal gap: **32px**
- active-tab underline: **2px**

Tab typography:

- 13px
- 16px line-height
- weight 500

Inactive tab:

- tertiary text color

Active tab:

- blue `#4176E6` light
- blue `#7AAAFF` dark

---

# 9. Composer

The composer is the main signature floating surface.

## 9.1 Outer card

```css
width: 100%;
max-width: conversation-width + 32px;
padding-top: 8px;
border: 0;
border-radius: 28px;
background: <composer surface>;
box-shadow: <soft elevation>;
display: flex;
flex-direction: column;
gap: 12px;
```

Composer surface:

- light `#FFFFFF`
- dark `#2C2C2E`

Elevation stroke:

- light `rgba(0, 0, 0, 0.10)`
- dark `rgba(255, 255, 255, 0.12)`

## 9.2 Text area

Default:

- text size: **14px**
- line-height: **24px**
- text color:
  - light `#0F1115`
  - dark `#F9FAFB`
- caret:
  - light `#4176E6`
  - dark `#7AAAFF`

Docked minimum text-area height:

- **36px**

Hero/empty-state minimum:

- **52px**

Input padding:

```text
top 4px
right 8px
bottom 0
left 14px
```

The scroll viewport adds a 4px right offset, preserving the effective text column.

Maximum scrolling draft height:

- **336px**
- equivalent to 14 × 24px lines

Placeholder:

- light `#ADB2B8`
- dark `#81858C`

Docked placeholder is one-line ellipsized. Hero placeholder may occupy two lines.

## 9.3 Toolbar

Toolbar outer row:

- horizontal control-group gap: **12px**
- compact gap under a 560px container width: **8px**
- row padding: **2px 8px 6px**

Left and right action groups remain separate; the right group may wrap to a new line instead of crushing the left controls.

### Attach button

- 28×28px
- circular
- light background `#F5F6F7`
- dark background `#353638`

### Mode/select chips

- height: **28px**
- radius: **8px**
- text: 13px / 20px
- weight: 500
- horizontal padding: 8px left, 20px right for chevron room
- transparent at rest
- hover uses the standard hover overlay

### Send button

- 34×34px
- circular
- light fill `#4176E6`
- dark fill `#7AAAFF`
- glyph: white
- disabled opacity: **0.4**
- vertically offset upward by **2px**
- fill transition: **100ms**

The send action is intentionally more visually prominent than ordinary buttons.

## 9.4 Composer stack

Cards above the composer share a vertical stack gap of:

- **6px**

---

# 10. User message bubble

User messages use a flat R20 card.

```css
max-width: 100%;
border-radius: 20px;
padding: 10px 16px;
font-size: 14px;
line-height: 22px;
white-space: pre-wrap;
word-break: break-word;
```

Background:

- light `#EDF3FE`
- dark `#2C2C2E`

Text:

- light `#0F1115`
- dark `#F9FAFB`

Do not add elevation.

---

# 11. Buttons

## 11.1 Standard button

- height: **36px**
- radius: **12px**
- horizontal padding: **14px**
- icon/text gap: **4px**
- text: **14px / 22px**
- icon box: **16×16px**

## 11.2 Compact button

- height: **28px**
- radius: **8px**
- horizontal padding: **10px**
- text: **12px / 18px**

## 11.3 Primary

Light:

- fill `#0F1115`
- text `#FFFFFF`

Dark:

- fill `#F9FAFB`
- text `#0F1115`

Primary hover:

- light `#43454A`
- dark `#EBEEF2`

## 11.4 Ghost

Rest:

- transparent

Hover:

- standard hover overlay

Pressed:

- standard active overlay

## 11.5 Outline

The visual outline is a **0.5px inset hairline**. Preserve layout without adding a thick visible border.

## 11.6 Disabled

- opacity: **0.4**
- cursor: not-allowed

Do not change dimensions or radius in disabled/loading states.

---

# 12. Menus

Normal menu:

- outer radius: **16px**
- padding: **4px**
- item radius: **12px**

Compact menu:

- outer radius: **12px**
- padding: **4px**
- item radius: **8px**

Normal menus use the translucent menu material and 40px backdrop blur.

The menu background effect is isolated to its own background layer so nested menus/fixed overlays are not distorted by the parent backdrop-filter context.

Menu separators use neutral hairline geometry.

---

# 13. Segmented controls

## Segmented control

- outer radius: **12px**
- inset: **4px**
- segment/indicator radius: **8px**

The indicator is elevated softly rather than separated with a thick border.

## Segmented tabs

Default medium:

- outer radius: **16px**
- height: **42px**
- inset: **4px**
- segment/indicator radius: **12px**

Small:

- height: **34px**
- inset: **2px**

Do not change segment radius when selected.

---

# 14. Settings cards

Default settings card:

- radius: **20px**
- background:
  - light `#FFFFFF`
  - dark `#2C2C2E`
- border:
  - light `0.5px solid rgba(0, 0, 0, 0.16)`
  - dark `0.5px solid rgba(255, 255, 255, 0.20)`

Settings cards are normally **flat**.

Nested editors generally use R16.

Do not add a shadow simply to separate one settings card or tab.

---

# 15. Links and artifact references

Normal interactive text links:

- light `#4176E6`
- dark `#7AAAFF`
- weight: **500**
- no underline at rest
- dotted underline on hover/focus
- underline offset: **3px**

File/artifact-leading links may use a 14px category/site glyph before the text.

Do not underline every link permanently.

---

# 16. Status indicators

Use semantic colors rather than generic blue.

Suggested compact state-dot colors:

- done: violet
- warning: amber
- error: red
- idle: neutral
- ongoing: neutral rotating loader

A typical visible state-dot slot is **10px**; the ongoing loader may occupy a **14px** slot.

Status marks are supporting indicators, not large colored badges.

---

# 17. Scrollbars

Default WebKit scrollbar visible width:

- **5px**

The page/base surface uses one neutral thumb pair; elevated surfaces rebind to a slightly different neutral pair.

Light:

- normal thumb `#E5E5E5`
- hover thumb `#D4D4D4`

Dark page:

- normal thumb `#3C3C3D`
- hover thumb `#545557`

Dark elevated surface:

- normal thumb `#545557`
- hover thumb `#65676B`

Avoid component-specific scrollbar designs.

---

# 18. Motion

## 18.1 Shared timing

```css
--standard-easing: cubic-bezier(0.4, 0, 0.2, 1);
--fast: 100ms;
--normal: 200ms;
--slow: 300ms;
```

Use motion to communicate state change, not as decoration.

## 18.2 Animated rows

- movement: **200ms**
- entry fade: **100ms**
- exit fade: **100ms**
- easing: ease-out
- only activates after local pointer/keyboard interaction
- disabled under reduced motion

## 18.3 Text shimmer

- initial delay: **300ms**
- loop: **1500ms**
- movement portion: first **1000ms**
- rest: final **500ms**
- mask angle: approximately **105°**
- reduced motion: remove the decorative sweep

## 18.4 Composer

Send-button background:

- **100ms**

Sending spinner:

- normal: **800ms** linear loop
- reduced motion: **2400ms** linear loop

Pending dot:

- **1000ms**
- opacity alternates between approximately 0.35 and 1

## 18.5 Direct manipulation

Do not animate behind the pointer during column resizing.

Dragging and immediate fullscreen geometry changes must track directly.

---

# 19. Hover and input modality

All hover-only visual changes should be gated behind actual hover capability.

Use the equivalent of:

```css
@media (hover: hover) {
  /* hover visuals */
}
```

A touch-first device must remain usable without hover.

Coarse-pointer devices may increase input text to at least **16px** to prevent small-touch text-entry behavior.

Keyboard focus remains independent of hover capability.

---

# 20. Spacing behavior

There is no single global spacing token ladder in the original UI. Reproduce the observed component rhythms instead of inventing one.

Common values:

- **4px** — icon/text gap, compact inset, menu padding
- **6px** — composer stack gap
- **8px** — toolbar/control gap, dock inset, compact padding
- **10px** — message vertical padding, title cluster gap
- **12px** — composer/card group gap, toolbar group gap
- **14px** — composer text left inset, standard button horizontal region nearby
- **16px** — message horizontal padding, conversation side clearance
- **20px** — shell/header cluster separation
- **28px** — conversation header right gutter
- **32px** — view-tab spacing and composer-over-content width delta

These values are contextual. Do not promote every occurrence into a universal spacing rule.

---

# 21. Hard rules

1. **0 arbitrary feature-local palette colors.**
2. **0 ordinary UI roles using Montserrat.**
3. **1 radius tier per component state family.**
4. **1 elevation recipe per elevated surface.**
5. **0 neutral real borders on top of an elevation hairline.**
6. Neutral flat borders are normally **0.5px**.
7. Reuse the existing visual recipes before creating a second version of the same control.
8. Do not add Tailwind-style utility visual logic or a second component-library aesthetic.
9. Do not create feature-specific light/dark selector branches; theme switching changes semantic values globally.
10. Do not create independent transcript/composer width constants.
11. Do not enable hover visuals on devices without hover capability.
12. Do not use heavy shadows, oversized rounded cards, decorative gradients, or saturated page backgrounds as ordinary structure.
13. Do not make every compact control pill-shaped.
14. Do not use 1px+ neutral borders merely for stronger separation; use surface tone, semantic state, or elevation.
15. Do not remove keyboard focus feedback.

---

# 22. Reconstruction checklist

A reproduction matches the design language when all of the following are true:

- [ ] Light canvas is `#FFFFFF`; dark canvas is `#151517`.
- [ ] Primary text is `#0F1115` light / `#F9FAFB` dark.
- [ ] Main blue is `#4176E6` light / `#7AAAFF` dark.
- [ ] Ordinary UI uses the system font stack at 14px default.
- [ ] Radius choices come from 4/8/12/16/20/28px.
- [ ] Rounded ordinary surfaces use superellipse(1.5) where supported.
- [ ] Circles/pills explicitly use round geometry.
- [ ] Flat neutral borders are 0.5px.
- [ ] Elevated surfaces have no real neutral border.
- [ ] Sidebar defaults to 280px and auto-collapses below 1024px.
- [ ] Conversation width is 680–920px with a 64% fluid target.
- [ ] Composer maximum is 32px wider than the conversation axis.
- [ ] Composer is R28 with the soft elevation recipe.
- [ ] User message bubble is R20 with 10px × 16px padding.
- [ ] Standard buttons are H36/R12; compact buttons are H28/R8.
- [ ] Normal menus are R16 with 4px padding and R12 items.
- [ ] Hover paint is hover-capability gated.
- [ ] Focus is visibly blue for keyboard navigation.
- [ ] Reduced-motion behavior exists for animated rows and text shimmer.
- [ ] Resize/direct manipulation does not lag behind the pointer.

---
