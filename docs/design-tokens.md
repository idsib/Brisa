# Brisa design tokens and BloodHeroUI

[BloodHeroUI](https://github.com/Porabuild/BloodHeroUI) is a typed component library for the [Blood](https://github.com/anomalyco/blood) language (`pkg/ui`). It ships `hero.theme` semantic tokens, Light/Dark appearances, accent presets and accessibility-oriented focus, surface and border ramps. It is not a Rust crate and does not target GPUI, so Brisa does not add it as a dependency or replace its stack.

Brisa keeps its Rust + GPUI implementation and adopts the compatible ideas from the BloodHeroUI token model:

| Role | BloodHeroUI token | Brisa AMOLED value | Brisa Dark value |
| --- | --- | --- | --- |
| Page background | `background` | `#000000` | `#12161e` |
| Primary text | `foreground` | `#f5f5f7` | `#f3f7fc` |
| Secondary text | `muted` | `#a1a1aa` | `#adbacc` |
| Card / input surface | `surface` | `#0a0a0a` | `#1d2430` |
| Control outline | `border` | `#27272a` | `#303b4c` |
| Primary action | `accent` | `#4f8cff` | `#295fcd` |
| Selected fill | `segment` / accent tint | `#14223d` | `#223859` |
| Focus ring / selected text | `focus` | `#b3ccff` | `#9fc9ff` |

The AMOLED theme is stored as `theme: 3` in `settings.json` and validated on load. It uses a true `#000000` page background while retaining a visible card surface, border and focus contrast so controls remain distinguishable on OLED panels without turning the whole interface into pure black.

## Limits

- BloodHeroUI components, Blood package manifests, Lucide icon wiring and Blood's scene tests are not reused; Brisa continues to use GPUI primitives and the icons already embedded in the repository.
- Only the token roles and accessibility principles were ported. Radii and spacing continue to follow Brisa's existing GPUI layout scale, which is already close to BloodHeroUI's defaults (4 px spacing unit, 8 px base radius).
- Contrast was checked for the AMOLED palette against WCAG AA for normal text on the surface and background values. No physical OLED power measurement is claimed from color values alone.
