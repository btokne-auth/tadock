# UI references

GitHub repos collected while designing Sipot (a Flutter Android app), written so another project can use them. Licenses checked Dec 23, 2026.

**These are tools and ideas, not a look to copy.** Each project keeps its own style in its own `DESIGN.md`. If a repo here disagrees with that file, `DESIGN.md` wins.

## Quick pick

| I need to... | Use |
| --- | --- |
| Decide if and how something should move | Emil Kowalski's skills |
| Fix small things that feel "off" | make-interfaces-feel-better |
| Check a screen for AI-looking design | Impeccable, or Hallmark for web pages |
| Follow Apple's guidelines | apple-design-skill |
| Build a Dynamic Island-style element | islandcn, agent-island |
| Get animation ideas | open-swiftui-animations |
| Show live status on Android 16+ | LiveBridge (ideas), flutter_local_notifications (code) |

## Design skills

Instructions an AI coding tool can read. They can be installed, or just read for their rules.

| Repo | License | Purpose | When to use it |
| --- | --- | --- | --- |
| [emilkowalski/skills](https://github.com/emilkowalski/skills) | MIT | Motion and polish: what to animate, timing, gestures, interruptible motion, removing extra animation | Building or reviewing motion |
| [make-interfaces-feel-better](https://github.com/jakubkrehel/make-interfaces-feel-better) | MIT | Small details: feedback, spacing, corners, icons, text that shifts | Polishing a screen that already works |
| [impeccable](https://github.com/pbakaus/impeccable) | Apache 2.0 | Design reviews (`critique`, `audit`, `polish`) and a checker for AI-looking patterns | Before calling a screen done |
| [hallmark](https://github.com/nutlope/hallmark) | MIT | Builds, redesigns or audits web pages so they don't look AI-generated | Mostly web. Use its audit if the project already has its own look |
| [apple-design-skill](https://github.com/dickwu/apple-design-skill) | MIT | Reviews UI against Apple's Human Interface Guidelines; covers Flutter, React Native, SwiftUI and web | Apple-style layout, motion, empty screens |
| [uizze](https://github.com/uizze/uizze) (Anti UI Slop) | Mixed: MIT and Apache 2.0 | Rules against generic UI, based on real app screens | A second opinion on web or iOS UI |

## Visual and motion references

| Repo | License | Built for | Useful for |
| --- | --- | --- | --- |
| [islandcn](https://github.com/opencoredev/islandcn) | MIT | React | Dynamic Island-style component, with spring timings measured from the real one |
| [agent-island](https://github.com/1413jean/agent-island) | MIT | macOS | Dot-screen look, and status messages that say the cause and next step |
| [open-swiftui-animations](https://github.com/amosgyamfi/open-swiftui-animations) | **None found** | SwiftUI | Animation ideas. **Look only, don't copy code** |
| [LiveBridge](https://github.com/appsfolder/livebridge) | **GPL-3.0** | Android (Flutter + Kotlin) | How Android Live Updates can look. **Don't copy code** unless the project will also be GPL-3.0 |

## Flutter packages

Only for Flutter projects.

| Package | License | Purpose |
| --- | --- | --- |
| [material_ui](https://github.com/flutter/packages/tree/main/packages/material_ui) | BSD-3 | Google's standard buttons, text fields and other parts |
| [flutter_local_notifications](https://github.com/MaikuB/flutter_local_notifications) | BSD-3 | Notifications, and Live Updates on Android 16+ (version 23 or newer) |
| [flutter_overlay_window](https://github.com/X-SLAYER/flutter_overlay_window) | MIT | Shows a small window over other apps. Needs the "display over other apps" permission |

## Fonts

[Inter](https://github.com/rsms/inter) and [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono), both under the SIL Open Font License. These are Sipot's fonts, so pick different ones if the new project needs its own look. Impeccable also lists "Inter for everything" as a common AI-looking habit.

## Not a repo

- **Bryl Lim** (bryllim.com): clean alignment and proportions
- **Material Design 3** (m3.material.io): how Android apps normally behave

## License rules

- **MIT, BSD-3, Apache 2.0:** code can be reused if the license notice is kept.
- **GPL-3.0:** sharing an app that contains its code means sharing that app's code under GPL-3.0 too.
- **No license:** no permission to reuse the code.
- Ideas, such as timings and layout approaches, are fine to learn from.

## Design rules that apply to every project

- No coloured strip on the left side of cards, banners or tiles
- No gradients
- No icon tiles (an icon inside a coloured rounded square)
- No colour-coding everything
- Nothing generic or AI-looking
- Don't reuse the look of another project unless Pau asks

## How Sipot used these (example only)

- islandcn's timings for its floating pill, with its own bounce amounts
- agent-island's dot look as inspiration for its own dot shapes
- apple-design-skill for slides, page dots and empty screens
- The first four design skills in the table are named in its docs, but no full review with them has been recorded yet
