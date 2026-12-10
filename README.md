https://github.com/user-attachments/assets/a970f7fb-32fb-4275-9726-012861f1c5cf

[Glisse](https://glisse.kelvinzhang.ca) is a faithful implementation of Apple's Liquid Glass for the web.

## Usage

Glisse is on [npm](https://www.npmjs.com/package/glisse). To start using the library, install it in your project:

```bash
npm install glisse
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

## Documentation

See every component, with live examples and code, at [glisse.kelvinzhang.ca](https://glisse.kelvinzhang.ca).

## Agent skill

[`skills/glisse`](skills/glisse) teaches coding agents to use Glisse: which component to reach for, how to compose and theme them, and the mistakes to avoid. Add it to your project with:

```sh
npx skills add 0kzh/glisse
```

## Docs site

The docs live in `site/`, and run against the library's source:

```sh
npm install            # the library's dependencies, which the site's type check needs too
cd site && npm install
npm run dev            # http://localhost:5199
```

## Glisse for GPUI

The same component system is ported to Rust on **official gpui 0.3.0 plus a
small backdrop patch**: `RenderOnce` components in `crates/components`, the
platform surface in `crates/foundation`, and the Aurora agent in `crates/demo`.
`patched/` is the official release with the backdrop pass added; the diff lives
in `patches/backdrop.patch` and is reproducible with
`scripts/prepare-patched.sh`.

Applications that use the components must add the same `[patch.crates-io]`
table. `glisse-gpui-foundation` fails at compile time if the patched gpui is
missing.

> The WebAssembly build compiles, but the official 0.3.0 web platform still has
> a canvas presentation issue; see [docs/PLAN.md §6](docs/PLAN.md#6-当前已知问题).

```sh
cargo run -p glisse-demo                       # native
cargo run -p glisse-demo --features bench --bin glisse-bench   # 120-frame bench + screenshot
cd crates/demo && trunk serve                  # http://127.0.0.1:8080

scripts/fetch-refs.sh        # .ref/gpui + .ref/gpui-kit (reference only)
scripts/prepare-patched.sh   # rebuild patched/ from official crates + patch
```

See [docs/PLAN.md](docs/PLAN.md) for the decision and update policy,
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the crate graph and downstream
contract, [`crates/components/README.md`](crates/components/README.md) and the
[`glisse-gpui` skill](skills/glisse-gpui/SKILL.md).

## License

MIT
