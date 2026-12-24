# Examples

Two characters that share the packages in `packages/`.

| File | Shows |
|---|---|
| `hero.ron` | A character made from `@example/starter` |
| `winter-cat.ron` | The same body with clothes from another package, recolored parts, animal ears, a tail, and a hat that changes the hair |

| Package | Contents |
|---|---|
| `@charasprite/base` | The humanoid rig, its quarter view, a body type, a head type and palettes |
| `@example/starter` | A body, head, face, hair, clothes, animal ears, a tail and a sword |
| `@example/winter` | A coat, a cap and a palette |

Run these from the root of the repository. The output goes to `target/`.

```
cargo run -p charasprite-cli -- check examples/hero.ron
cargo run -p charasprite-cli -- sheet examples/winter-cat.ron target/winter-cat.png --pose walk --light "-1,-1,2,1"
cargo run -p charasprite-cli -- render examples/hero.ron target/hero-face.png --crop face
```
