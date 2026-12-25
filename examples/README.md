# Examples

A project with two characters that share the packages in `packages/`.

| File | Shows |
|---|---|
| `charasprite.yaml` | The packages that the characters can use |
| `hero.chara.yaml` | A character that can use everything in `@example/starter`, and only the cap from `@example/winter` |
| `hero-normal.chara-look.yaml` | What it wears: a body, clothes and a sword |
| `winter-cat.chara.yaml` | A character that can use both packages, with its own skin color in every look |
| `winter-cat-normal.chara-look.yaml` | The same body with clothes from another package, recolored parts, animal ears, a tail, and a hat that changes the hair |

| Package | Contents |
|---|---|
| `@charasprite/base` | The humanoid rig, its quarter view, and one shape each for bodies and heads |
| `@example/starter` | A body, head, face, hair, clothes, animal ears, a tail and a sword |
| `@example/winter` | A coat and a cap |

Each package is in a folder named after its series, such as `@charasprite/base/0.1/` for 0.1.x. Another series can be placed beside it, such as `0.2/`.

The pixels and shadows are plain text files in the folder next to each component, such as `components/coat/` for `components/coat.chara-component.yaml`. The component says in which order to show them and where to place them.

In VS Code, the YAML extension (`redhat.vscode-yaml`) completes and checks these files with the JSON Schemas in `schemas/`. After changing the types in `crates/format`, update them with `cargo run -p charasprite-schema`.

`check` checks every look of the character, and `sheet` and `render` draw its default look. All of them also accept a look, such as `examples/hero-normal.chara-look.yaml`.

`gui` opens the project folder given as an argument, or the current folder. It is only in programs built with the feature `gui`, because Bevy takes long to build. It saves changes over the look or as a new look. Saving over a look rewrites its file, so comments and anchors (`&name`) in it are lost.

Run these from the root of the repository. The output goes to `target/`.

```
cargo run -p charasprite-cli --features gui -- gui examples
cargo run -p charasprite-cli -- check examples/hero.chara.yaml
cargo run -p charasprite-cli -- sheet examples/winter-cat.chara.yaml target/winter-cat.png --pose walk
cargo run -p charasprite-cli -- render examples/hero.chara.yaml target/hero-face.png --crop face
cargo run -p charasprite-package-cli -- check examples/packages/@example/starter/0.1
```

Shadows are drawn as in the art (`Drawn`). Add `--shadow "-1,-1,2,1"` to compute them from a light instead, or `--shadow Off` to leave them out.
