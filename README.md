# Glisse Fast

![描述](access/image.png)

**[Live demo →](https://wwog.github.io/glisse-fast/)** · **[Upstream Glisse](https://github.com/0kzh/glisse)** · **[MIT](LICENSE)**

Glisse Fast is a performance-focused fork of [Glisse](https://github.com/0kzh/glisse), a faithful implementation of Apple's Liquid Glass for the web. It keeps the upstream component API and optimizes lens rendering, scrolling and style recalculation.

This version tracks [Glisse v1.0.4](https://github.com/0kzh/glisse/tree/v1.0.4). Tab bars and segmented controls now stretch and rebound during drags, with a seven-ray colour fringe along the lifted lens in Chromium. Tab bars handle overlapping taps. Glass now defaults to 2px of blur, which you can override with `--lg-blur`.

The demo, **Aurora**, is an Apple-style agent app built entirely from Glisse components. It is deployed to GitHub Pages on every push.

## Performance

- **Three lens maps in one texture.** For ordinary lenses, a single RGBA image holds both directions of pull and the light. Filters encode the shape mask only when needed. The seven-ray fringe uses separate greyscale maps for each ray and reuses them as the lens lifts.
- **Most of the lens map is skipped.** Distance to a rounded rectangle takes a cheap straight-edge path with no `hypot`, pixels beyond the bend band return immediately, and pixels whose light and bend round to nothing are not shaded. The neutral background is written a word at a time instead of pixel by pixel.
- **Cheaper light math.** The common exponents (1, 1.5, 2, 3) use multiplication and a square root instead of `x ** p`; per-row and per-column direction values are precomputed; light settings are hoisted out of the inner loop.
- **Re-fitting only when something changed.** Each piece of glass remembers the box, radius, tint, theme and `--lg-*` values it was fitted for. A parent re-render — a streaming message, a ticking timer — no longer re-fits every piece of glass on the page.
- **One style read per fitting.** Filter fitting and rim painting share a single `getComputedStyle`, and the fit runs before the rim's style write, removing a style write → read round trip.
- **No second blur on an already-blurred window.** Glass on a `data-lg-surface` window keeps its tint, rim and light but skips blurring a backdrop the window has already blurred.

Aurora's **Performance** panel (in the toolbar's menu) shows live FPS, frame time and dropped frames, with an optional stress mode, so the difference can be measured on your own machine.

## Fixes

- **Scrolling no longer fights the hand.** While a pointer holds the scrollbar, the synced view stops following and catches up on release. Previously a streamed line or a resized row could move the bar out from under the pointer.
- **No snap-back when content grows.** The bar's echo of a programmatic scroll is ignored, so a view that just grew past the bar's old end is not pulled back to where it was.
- **Rim and filter no longer force each other's style calculation.** Painting the rim after fitting, with one shared style read, removes the repeated forced recalculation.
- **Controls on a glass window no longer blur the same backdrop twice**, removing the stacked double frost the layering used to produce.

## Live demo

<https://wwog.github.io/glisse-fast/>

Aurora is a desktop-like agent app — sidebar, streaming thread, composer, settings, sheets, menus and a glass HUD — made only of Glisse components.

## Install

The fork is not published to npm. Install it straight from GitHub; npm builds the package during install through the `prepare` script:

```sh
npm install github:wwog/glisse-fast
```

Or pin a commit:

```sh
npm install github:wwog/glisse-fast#<commit>
```

For local development:

```sh
git clone https://github.com/wwog/glisse-fast.git
cd glisse-fast
npm install
npm run build
```

Then use the components anywhere. Their styles come with them.

```tsx
import { Button, Switch } from "glisse";

function Settings() {
  return (
    <div>
      <Switch aria-label="Wi-Fi" defaultChecked />
      <Button variant="filled">Continue</Button>
    </div>
  );
}
```

Requires React 18 or later.

## Development

```sh
npm install            # library dependencies
npm test               # upstream component tests and fork regressions
npm run typecheck
npm run build          # dist/

cd site && npm install
npm run dev            # http://localhost:5199
```

`site/` compiles the library from `src/` through a Vite alias, so a change to the glass shows in the demo immediately.

The [`skills/glisse`](skills/glisse) skill teaches coding agents which component to reach for, how to compose and theme them, and the mistakes to avoid:

```sh
npx skills add wwog/glisse-fast
```

## Deployment

[`.github/workflows/deploy.yml`](.github/workflows/deploy.yml) typechecks and builds the library, builds `site/` with `GITHUB_PAGES_BASE=/<repo>/`, and publishes it to GitHub Pages on every push to `main`.

GitHub Pages has to use Actions as its source once: open **Settings → Pages** and set **Build and deployment → Source** to **GitHub Actions**. A workflow's default `GITHUB_TOKEN` cannot change that repository setting.

To build the Pages bundle locally:

```sh
cd site
GITHUB_PAGES_BASE=/glisse-fast/ npm run build
GITHUB_PAGES_BASE=/glisse-fast/ npm run preview
```

## Documentation

Glisse Fast keeps upstream's components and API. Upstream's documentation site, with live examples and code for every component, is at [glisse.kelvinzhang.ca](https://glisse.kelvinzhang.ca).

## Upstream and license

Glisse Fast is based on [Glisse](https://github.com/0kzh/glisse) by [Kelvin Zhang](https://github.com/0kzh). The components, their names and their API are his work. This fork changes the rendering internals and adds the Aurora demo and the GitHub Pages deployment.

MIT — see [LICENSE](LICENSE).
