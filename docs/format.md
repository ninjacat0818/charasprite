# charasprite data format specification (draft)

A sprite data format that expresses characters as combinations of components.
Files are written in YAML 1.2, with the extension `.yaml`. Only drawings are plain text files (chapter 6). In the examples, comments such as `# other poses` mark places where repetition of the same structure is omitted.

- Unknown fields, and writing the same key twice in one map, are errors.
- Text that begins with `@` or `#`, such as IDs and colors, needs quotes. Names that look like another type, such as `1`, `true` or `null`, also need quotes. Only the keys of `areas` are written without them.
- A value that is used more than once can be named with `&name` and repeated with `*name`. It means the same as writing the value again. Merge keys (`<<`) cannot be used.
- Where a value has several forms, the name of the form is the key, as in `{Mirror: Right}`. A form without contents is only its name, as in `Hidden`.

## 1. Overview

| Data | Role |
|---|---|
| Package | Unit of distribution. Namespace, license, dependencies |
| Rig | Meaning that does not depend on the viewpoint. Kinds of parts, parent-child rules, how things are worn, pose names, shared colors |
| View | Appearance from one viewpoint. Style, directions, layers, positions, frames |
| Shape | Agreement on the outline of a kind, which its components and the parts drawn to fit them follow. For example, a body shape is followed by bodies and clothes, and a head shape by heads, faces, hair and hats |
| Component | A part such as a body, hair or clothes. Holds its meaning, its areas with their colors, and its art for each view |
| Grid | The pixels or shadows of one drawing, used by the art in the file it belongs to |
| Extra art | Adds art for another view to an existing component |
| Character | The components that one character can wear, and its fixed colors |
| Look | What a character wears: a tree of combined components with their colors |
| Project | The packages that its characters can use |

```
rig (humanoid)
├─ view (humanoid-quarter-48-48) ─ QuarterView art
└─ view (humanoid-side)    ─ SideView art
```

- A view belongs to one rig and has one style.
- Components and looks belong to a rig and mean the same thing in every view.
- Data with different rigs is not compatible. Use separate rigs for different structures, such as humanoids and quadrupeds.
- Rendering uses only the art of the selected view, so art in different styles never mixes.

### ID rules

| Form | Refers to | Example |
|---|---|---|
| `@namespace/package` | A package | `@alice/winter-clothes` |
| `@namespace/package/name` | Data inside a package | `@alice/winter-clothes/coat` |

- The namespace is the person or group that publishes the package.
- `@` is required. The namespace, package and name can use only lowercase ASCII letters, digits, `-` and `_`.
- In `chara-package.yaml`, `id` is the full package ID. In every other YAML file, `id` is only the name, such as `coat`. Its full ID follows from the package that contains the file.
- Always reference data by its full ID, even within the same package.
- The folder inside the package is not part of the ID. Names must be unique within the same type of data in a package. The field that holds a reference determines the type.
- Moving data to another package changes its ID. To move published data, keep the original and add a copy to the other package.
- An ID does not contain a version. Which version it refers to is determined by `dependencies` in the package or project that contains the reference (chapter 2).
- Within the same major version, never change the meaning of a published ID (chapter 2).
- Names inside a rig or view (`body`, `walk` and so on) are not IDs, so they are written without a namespace or package.

## 2. Packages

```
winter-clothes/1/   series 1 of the package (1.x)
├─ chara-package.yaml
├─ rigs/         *.chara-rig.yaml        rigs
├─ views/        *.chara-view.yaml       views
├─ shapes/       *.chara-shape.yaml      shapes, such as body shapes and head shapes
├─ components/   *.chara-component.yaml  components
│  ├─ coat.chara-component.yaml
│  └─ coat/      *.txt                   pixels and shadows used in coat.chara-component.yaml
└─ arts/         *.chara-art.yaml        extra art
```

Folders that are not needed can be omitted. Pixels are written as text, so a package contains no images.
The kind of data is also in the file name, so that an editor can choose a schema by the name alone, such as `*.chara-component.yaml`. The JSON Schemas are in `schemas/`. They check only one file at a time, so rules that involve other files, such as whether an ID exists or whether art must be a list, are left to the validation (chapter 10).
The drawings of `coat.chara-component.yaml` are in the folder `coat/` next to it. The same applies to the other files with art or templates: those in `arts/` and `shapes/` (chapter 6).

```yaml
# chara-package.yaml
format: 1  # version of the data format
id: "@alice/winter-clothes"
version: "1.2.0"
license: CC-BY-4.0
credits: [{name: Alice, url: "https://example.com"}]
dependencies: {"@charasprite/base": "1.0.0", "@bob/bodies": "2.1.0"}  # lowest versions needed
```

`dependencies` lists every package whose data is referenced directly. A package needed only by one of them is not listed.

### Versions and compatibility

`version` has the form `major.minor.patch` and is raised according to the change.

| Version to raise | Change |
|---|---|
| Patch | Fixes to mistakes in art or descriptions |
| Minor | Added IDs, and compatible additions to rigs, views, components and extra art |
| Major | Breaking changes: removal of published IDs, incompatible changes to rigs, views, shapes, components and extra art, and moving a package in `dependencies` to another series |

Chapter 3 defines which changes to rigs and views are compatible, chapter 5 does so for shapes and areas, and chapter 6 for the rest of components and for extra art.

Versions that stay compatible with each other form a **series**.

| Version | Series |
|---|---|
| `1.0.0` or later | The major version. `1.2.0` and `1.4.1` are both in `1` |
| Before `1.0.0` | `0` and the minor version. `0.3.1` is in `0.3`. These are prototypes, so raising the minor version may break anything |

- `dependencies` gives the lowest version needed. It is satisfied by that version or any later one in the same series.
- The package must work with that lowest version, not only with the newest. If it uses something that was added in 1.3.0, it asks for at least 1.3.0. A project can keep an older version for as long as it satisfies everyone, so a version that is too low breaks there.
- Different series of one package are treated as different packages. They can be loaded together, and the same ID refers to different data in each of them.
- A package can depend on only one series of another package, and cannot depend on itself.
- A project also uses only one series of each package, so all of its characters move to a new series together.

For example, suppose `@charasprite/base` 2.0.0 changes the rig `humanoid` in a breaking way.

```
@alice/winter-clothes  depends on @charasprite/base 1.0.0  → humanoid of series 1
@bob/bodies            depends on @charasprite/base 2.0.0  → humanoid of series 2
```

- Both packages can be loaded, and characters can be made with either, in separate projects.
- `humanoid` of series 1 and of series 2 are different rigs. Clothes for one cannot be worn with a body for the other.
- Shapes and views belong to a rig, so they are also separate for each series, even if their files did not change.

Raising the major version of a package that many others depend on splits its components into two groups until everyone follows. Prefer compatible additions, and gather breaking changes into one release.

### Projects

A project is a folder with `charasprite.yaml`, the characters and their looks. Packages are placed in a local `packages/` folder next to them. The path under it is the package ID followed by the series.

```
my-characters/
├─ charasprite.yaml              the packages that the characters can use
├─ hero.chara.yaml               character
├─ hero-normal.chara-look.yaml   look of hero
├─ hero-winter.chara-look.yaml   another look of hero
├─ villager.chara.yaml           shares the same packages
├─ villager-normal.chara-look.yaml
└─ packages/
   ├─ @charasprite/
   │  └─ base/
   │     ├─ 1/
   │     │  ├─ chara-package.yaml   id: "@charasprite/base", version: "1.3.0"
   │     │  └─ rigs/humanoid.chara-rig.yaml
   │     └─ 2/
   │        ├─ chara-package.yaml   id: "@charasprite/base", version: "2.0.1"
   │        └─ rigs/humanoid.chara-rig.yaml
   ├─ @bob/
   │  └─ bodies/
   │     └─ 2/
   │        ├─ chara-package.yaml   id: "@bob/bodies", version: "2.1.0"
   │        └─ components/body-a.chara-component.yaml
   └─ @alice/
      └─ winter-clothes/
         └─ 1/
            ├─ chara-package.yaml   id: "@alice/winter-clothes", version: "1.2.0"
            ├─ components/coat.chara-component.yaml
            └─ components/coat/stand/down/0.pixels.txt
```

- The folder path under `packages/` must match the `id` and the series of the `version` in `chara-package.yaml`. The folder is `1`, not `1.3.0`.
- The file name of a character ends with `.chara.yaml`, and that of a look with `.chara-look.yaml`. What comes before it is the name of the character or the look, and is free. They have no `id`, because they are not referenced from other projects.
- Characters and looks are read only from the folder that contains `charasprite.yaml`, not from the folders in it. Other files there are ignored.
- Each YAML file in a package defines one piece of data, and its file name is its `id`, `.chara-`, the kind of data and `.yaml`. The component with `id: coat` is in `coat.chara-component.yaml`.
- Only one version of each series is placed. Later versions of a series can replace earlier ones, so the latest is enough.

For example, in a project whose `dependencies` has `"@alice/winter-clothes": "1.2.0"`, `component: "@alice/winter-clothes/coat"` refers to `packages/@alice/winter-clothes/1/components/coat.chara-component.yaml`.
Characters and looks contain only IDs, never versions or the paths of packages. How packages are published, and installed in `packages/`, is in [`registry.md`](registry.md).

### Loading steps

1. Read the `chara-package.yaml` of every package in `packages/` and sort the packages by `dependencies`.
2. Read the pixels of the drawings, but not the shadows. Validate and register rigs, views, shapes, components and extra art, in that order.
3. Exclude only the packages that have problems and the packages that depend on them, and list the reasons.
4. Read `charasprite.yaml`, the characters and the looks, and assemble them. Report all missing assets together, with the packages they need, which are known from their IDs. If the root component is missing, the rig is unknown, so the rules of the rig are not checked and its package is not reported.
5. Read shadows when they are first needed, to draw `Drawn` shadows (chapter 7).

## 3. Rigs and views

This chapter defines the format rules shared by every rig.
The names and numbers of kinds, slots, tiers, regions, states, poses, layers and so on are not fixed by the format. The rig and view data define them.
Values fixed by the format are written in CapitalCase, such as `Down` and `Many`. Names defined by a rig, view or component, such as `stand`, `body` and `cloth`, can use only lowercase ASCII letters, digits, `-` and `_`.
Chapter 4 gives the concrete definition for humanoids.

### Rigs

The following example is a rig for a slime, which has no head.

```yaml
# in the package @carol/slimes
id: slime
poses:
  stand: {}
  jump:  {}
  squash: {fallback: stand}  # pose added later
default_pose: stand
shared_colors: {gel: "#7CC96B"}
wear:
  tiers: [inner, outer]  # innermost first
  regions: [top]
root: body
# head is omitted: views have no neck
kinds:
  body:
    by_pose: true
    slots:
      eyes: {accepts: [eyes], count: One}
      hat:  {accepts: [hat], count: Many}
  eyes: {}
  hat: {fits: body, wearable: [top]}
```

| Field | Meaning |
|---|---|
| `poses`, `default_pose` | Pose names, and the base pose. `fallback` is the pose used instead when a pose is not supported |
| `shared_colors` | Colors shared by the whole character, such as skin. The value is the color used when neither the character nor the look chooses one |
| `wear` | Tiers (listed from the innermost) and regions |
| `root` | The kind at the root of the tree |
| `head` | The kind drawn at the `neck` of the view. Omitted in rigs without a head |
| `kinds` | Component kinds and the slots of each |

Do not write anything that changes with the viewpoint in a rig, such as directions, positions or frames.

### Views

```yaml
id: slime-side
rig: "@carol/slimes/slime"
style: SideView  # QuarterView | Isometric | TopDown | SideView | Portrait
canvas: [32, 32]
ground: [16, 30]
# neck is omitted: the rig has no head
anchors:  # kind → slot → position of the child's base
  body:
    eyes: [18, 20]
    hat:  [16, 12]
directions:
  Right:
    Layers:  # rearmost first
      - {name: body, elevation: 0}
      - {name: eyes, elevation: 1}
      - {name: hat,  elevation: 2}
  Left: {Mirror: Right}  # Right flipped horizontally
poses:
  stand: {}  # frames: 1 when omitted
  jump:  {frames: 4, frame_ms: 100, playback: Once}  # Forward | Reverse | PingPong | PingPongReverse | Once
  # "squash" is omitted: this view draws it as stand
```

| Field | Meaning |
|---|---|
| `canvas` | The area that positions are based on. Art may extend beyond it |
| `ground` | Center of the feet. Can be omitted when the feet are not shown, and then there is no ground shadow |
| `neck` | Position where the base of the head is placed. Required if the rig has `head`, and not allowed otherwise |
| `anchors` | For each slot, the position where the child's base is placed |
| `directions` | Layers for each direction |
| `poses` | Every pose without `fallback` must be written. Poses with `fallback` can be omitted. `ground` and `directions` can be overridden per pose. `ground` can be overridden only when the view has one |
| `default_pose_only` | `false` when omitted. If `true`, every pose is drawn as `default_pose`, and only `default_pose` is written in `poses` |
| `omits` | Kinds that this view does not draw. Empty when omitted |
| `crops` | Named areas to cut out, for thumbnails and so on. Can be omitted |

- Views can be added later. Other people may add views to the same rig.
- Each view may choose its own layer names and number of layers.
- Frame counts and speeds may also differ between views.

### Portraits and thumbnails

There are two ways to show a character's face in a list or a conversation. Both use the same look, so changes of clothes and colors appear as they are.

| Way | When to use it |
|---|---|
| `crops` | Cuts out part of an ordinary view. No extra art is needed |
| A view with `style: Portrait` | Uses art drawn for the purpose, such as a large picture from the chest up |

`crops` is written with a name for each area.

| Field | Meaning |
|---|---|
| `origin` | `Canvas` (the top-left corner of the canvas, used when omitted) or `Neck` |
| `at` | Position of the top-left corner of the area, seen from `origin` |
| `size` | Width and height |

- `Neck` is `neck` moved by the offset that the body gives to the head. The face stays inside the area even when the height of the body differs. It can be used only when the view has `neck`.
- The offset is that of the first frame of the pose, so the area does not move between frames.
- In `Mirror` directions, the area is flipped in the same way as the art.
- The area may extend beyond the canvas.

The following view shows only the upper body.

```yaml
id: humanoid-portrait
rig: "@charasprite/base/humanoid"
style: Portrait
canvas: [128, 128]
# ground is omitted: the feet are not shown
neck: [64, 88]
default_pose_only: true
omits: [tail, wings, held_right, held_left, carried]
directions:
  Down:
    Layers:  # rearmost first
      - {name: hair_back,     elevation: 0}
      - {name: body,          elevation: 1}
      - {name: clothes,       elevation: 2}
      - {name: head,          elevation: 3}
      - {name: face,          elevation: 4}
      - {name: hair_front,    elevation: 5}
      - {name: feature_front, elevation: 6}
      - {name: hat_front,     elevation: 7}
poses: {stand: {}}
```

- A component of a kind in `omits` is not drawn, and neither are its children. Its `covers` have no effect. It needs no art for the view, and art for the view cannot be written.
- The `root` and `head` kinds cannot be written in `omits`.
- Components of the other kinds need art for the view as usual. Clothes without art are reported, not silently left out.
- With `default_pose_only`, `by_pose` components also need only `default_pose` art.
- `Portrait` can use every direction. `omits`, `default_pose_only` and `crops` can be used with any style.

### Parent-child relationships

A parent declares, through its slots, the kinds and the number of children it accepts. Combinations without a slot cannot be made.

| Count | Meaning |
|---|---|
| `One` | Exactly one |
| `Optional` | Zero or one |
| `Many` | Zero or more, in order |

The `anchors` of a view can be omitted.
A child is drawn with its base at the `anchors` position, and the parent writes the offset from there in `offsets`.

### Kind settings

| Setting | Meaning |
|---|---|
| `by_pose` | Each view requires art for every pose without `fallback`. Without this setting, or in a view with `default_pose_only`, only `default_pose` is required |
| `fits` | The kind it is made to fit, such as `fits: body` for clothes. It has separate art for each shape of that kind |
| `wearable` | Has a tier and regions. The value lists the regions it may occupy |
| `tiers` | List of tiers it may use. All tiers when omitted |
| `states` | States that are switched by the influence of other components |

### Art for each shape

With `fits`, a component has separate art for each shape (chapter 5) of another kind, called the base kind here. Any kind of the rig can be the base kind, and different kinds can use different ones.

- The shapes are those of the nearest component of the base kind above it in the tree. The component itself does not count.
- A kind with `fits` can be placed only under its base kind.
- Every component of a base kind has `shapes`.

### Pose fallback

In a view with `default_pose_only`, every pose is replaced with `default_pose`, and the rest of this section does not apply.

Neither views nor components have to support a pose that has `fallback`. If either of the following applies, the whole character is drawn in the `fallback` pose.

- The pose is not in the view's `poses`.
- For at least one `by_pose` component, the art being used does not have the pose.

If the replacement pose also has `fallback`, the same check is repeated.
The replacement pose is never used for only some of the components. This keeps the poses of the body and clothes from drifting apart.
Components that are not `by_pose` are not part of the check. If they have no art for the pose, their `default_pose` art is used.

When a `by_pose` component supports a pose that has `fallback`, write that pose in all `parts` of that art and in every slot written in `offsets`.

### Directions and layers

- Directions are chosen from `Down`, `Up`, `Left`, `Right` and the four diagonals (`DownLeft`, `UpLeft`, `UpRight`, `DownRight`). `SideView` can use only `Left` and `Right`.
- `order` is `Normal` when omitted. `Reversed` reverses the entire drawing order within that layer.
- `elevation` is the height toward the viewer, in pixels. It is used only to calculate `Computed` shadows (chapter 8). What is in front is decided by the order of the layers.
- `playback` is the order of the frames. It is `Forward` when omitted. All values except `Once` repeat.

  | `playback` | Order of 3 frames |
  |---|---|
  | `Forward` | 0, 1, 2, 0, 1, 2, … |
  | `Reverse` | 2, 1, 0, 2, 1, 0, … |
  | `PingPong` | 0, 1, 2, 1, 0, 1, … |
  | `PingPongReverse` | 2, 1, 0, 1, 2, 1, … |
  | `Once` | 0, 1, 2, 2, 2, 2, … |

### Heads

The following rules apply only when the rig specifies `head`.

- A component of the kind given in `head` is drawn with its base at `neck`. The body writes how far its own neck is from `neck` in the `offsets` of the slot that holds the head.
- There is no shape compatibility check between heads and bodies. Head-to-body proportions are not validated either.
- `offsets` move only the position. For poses where the angle of the head changes, such as lying down, provide art for that pose for the head and its children as well.

A rig that omits `head` cannot use `neck`.
Eyes, mouths and so on are attached directly to slots of `root`.

### Layered clothing and regions

- Across all slots of the same parent, two components cannot occupy the same region in the same tier.
- Within one slot, components are ordered from inner tiers to outer tiers. Within the same tier, the order is free.
- A component with empty `regions` never conflicts with others.

### Compatible changes

Only the following changes can be made to a published rig or view within the same series. Any change not listed here is treated as breaking, and needs a new series (chapter 2).

| Data | Compatible change |
|---|---|
| Rig | Adding a kind. Its `fits` cannot be an existing kind that was not a base kind before, because the components of that kind may have no `shapes` |
| | Adding an `Optional` or `Many` slot |
| | Adding a kind to the `accepts` of a slot |
| | Adding a pose with `fallback` |
| | Adding states, shared colors, tiers or regions. The order of existing tiers does not change |
| | Adding to the `wearable` and `tiers` of a kind |
| | Changing the value of a shared color. As with the colors of areas, only the appearance changes |
| View | Adding a pose with `fallback` |
| | Adding a layer. The order and `elevation` of existing layers do not change |
| | Adding a direction that is a `Mirror` of another direction |
| | Adding `anchors` to a slot that has none |
| | Adding `crops` |

Besides removals, renames and changes of meaning, breaking changes include the following.

- Adding a `One` slot. Existing looks have nothing in it.
- Adding a pose without `fallback`. Existing views, bodies and clothes have no art for it.
- Changing `canvas`, `ground`, `neck`, the positions of existing `anchors`, or frame counts. Existing art no longer lines up.
- Changing `omits` or `default_pose_only`. Existing art is no longer used, or art is missing.

Additions have the following limits.

- Only the author of a rig or view can change it. To add their own slots, other people create a separate rig.
- Components of a kind added later may not be drawable in older views that have no suitable layer.
- By comparing the old and new definitions, a tool can determine whether a change is compatible, except for changes in the meaning of names.

## 4. Standard humanoid

Definitions of the standard rig `@charasprite/base/humanoid` and the view `@charasprite/base/humanoid-quarter-48-48`.
The names and rules in this chapter are only for this humanoid and do not apply to other rigs.

### Humanoid rig

```yaml
id: humanoid
poses: {stand: {}, sit: {fallback: stand}, walk: {}, run: {fallback: walk}}
default_pose: stand
shared_colors:  # used when neither the character nor the look chooses one
  skin: "#F0B090"
  skin_outline: "#8A4B3C"
wear:
  tiers: [underwear, inner, middle, outer]  # innermost first
  regions: [
    head, neck, torso, arms, hands, legs, feet,
    grip_right, grip_left,  # inside the hand; gloves use hands
  ]
root: body
head: head  # kind drawn at the neck of the view
kinds:
  body:
    by_pose: true
    slots:
      head:   {accepts: [head], count: One}
      outfit: {accepts: [clothes], count: Many}  # innermost first
      tail:   {accepts: [tail], count: Optional}
      wings:  {accepts: [wings], count: Optional}
      right_hand: {accepts: [held_right], count: Optional}
      left_hand:  {accepts: [held_left], count: Optional}
      back:       {accepts: [carried], count: Many}
  head:
    slots:
      face:     {accepts: [face], count: One}
      hair:     {accepts: [hair], count: Optional}
      features: {accepts: [head_feature], count: Many}  # animal ears and horns
      headwear: {accepts: [headwear], count: Many}
  clothes:
    by_pose: true
    fits: body
    wearable: [neck, torso, arms, hands, legs, feet]  # cannot occupy head
    slots:
      decoration: {accepts: [accessory], count: Many}
  headwear: {fits: head, wearable: [head, neck]}
  hair: {fits: head, states: [pressed, hooded]}
  face: {fits: head}
  head_feature: {fits: head, states: [pressed, hooded]}
  tail: {states: [tucked]}
  wings: {states: [folded]}
  held_right: {tiers: [outer], wearable: [grip_right, grip_left]}
  held_left:  {tiers: [outer], wearable: [grip_left]}
  carried: {}
  accessory: {}
```

### Quarter view

```yaml
id: humanoid-quarter-48-48
rig: "@charasprite/base/humanoid"
style: QuarterView  # QuarterView | Isometric | TopDown | SideView | Portrait
canvas: [48, 48]    # area that positions are based on; art may extend beyond it
ground: [24, 44]    # center of the feet
neck: [24, 22]      # base of the neck; every head is drawn aligned to this position
anchors:  # kind → slot → position of the child's base
  body:
    tail:  [24, 34]
    wings: [24, 28]
    right_hand: [16, 34]
    left_hand:  [32, 34]
    back:  [24, 28]
crops:  # areas for thumbnails and so on
  face: {origin: Neck, at: [-14, -22], size: [28, 28]}
directions:
  Down: &down
    Layers:  # rearmost first
      - {name: held_back,     elevation: 0}  # handheld items
      - {name: hair_outer,    elevation: 0}
      - {name: hat_back,      elevation: 0}
      - {name: feature_back,  elevation: 0}  # animal ears and horns
      - {name: hair_back,     elevation: 0}
      - {name: wings_back,    elevation: 0}
      - {name: tail_back,     elevation: 0}
      - {name: carry_back,    elevation: 0}  # items carried on the back
      - {name: clothes_back,  elevation: 1, order: Reversed}
      - {name: body,          elevation: 2}
      - {name: clothes_front, elevation: 3}
      - {name: carry_front,   elevation: 3}
      - {name: tail_front,    elevation: 4}
      - {name: wings_front,   elevation: 4}
      - {name: head,          elevation: 4}
      - {name: face,          elevation: 4}
      - {name: hair_front,    elevation: 5}
      - {name: feature_front, elevation: 6}
      - {name: hat_front,     elevation: 7}
      - {name: held_front,    elevation: 8}
  Up:
    Layers:
      - {name: held_front,    elevation: 0}
      - {name: hat_front,     elevation: 0}
      - {name: feature_front, elevation: 0}
      - {name: hair_front,    elevation: 0}
      - {name: face,          elevation: 1}
      - {name: wings_front,   elevation: 1}
      - {name: tail_front,    elevation: 1}
      - {name: carry_front,   elevation: 1}
      - {name: clothes_front, elevation: 1, order: Reversed}
      - {name: body,          elevation: 2}
      - {name: clothes_back,  elevation: 3}
      - {name: carry_back,    elevation: 4}
      - {name: tail_back,     elevation: 4}
      - {name: wings_back,    elevation: 4}
      - {name: head,          elevation: 4}
      - {name: hair_back,     elevation: 5}
      - {name: feature_back,  elevation: 6}
      - {name: hat_back,      elevation: 7}
      - {name: hair_outer,    elevation: 8}
      - {name: held_back,     elevation: 8}
  Right: *down  # same as Down
  Left: {Mirror: Right}  # Right flipped horizontally
poses:  # ground and directions can be overridden per pose
  stand: {}  # frames: 1 when omitted
  sit:   {ground: [24, 40]}
  walk:  {frames: 4, frame_ms: 120, playback: Forward}  # Forward | Reverse | PingPong | PingPongReverse | Once
```

Layer names describe positions relative to the body, not front and back on the screen. `clothes_back` always means the back side of the clothes.

### Head and neck

- `head` draws the outline of the head, and `face` draws only the eyes, mouth and so on.
- The neck is drawn as part of the body, and the head is placed over it.
- Any head can be attached to any body.

### Animal ears and horns

- Animal ears and horns are `head_feature` and attach to the `features` slot of the head. A left and right pair is drawn as one component.
- `feature_front` is in front of the front hair, and `feature_back` is outside the back hair, toward the back of the head. Both are under hats.
- To hide the base under the hair, leave the hidden part undrawn.
- Animal ears and horns can be attached at the same time. They have no regions, so overlaps are not validated.
- Human ears are drawn in `head`. They do not disappear automatically when animal ears are attached, so use a head without ears if they are not wanted.

### Tails and wings

- Tails are `tail` and wings are `wings`, and each attaches to the body slot of the same name. The slots are separate because their bases are in different places.
- A pair of wings, or multiple tails, is drawn as one component.
- They are normally drawn in `tail_back` and `wings_back`. A tail wrapped around the front of the body is drawn in `tail_front`, and a wing that comes toward the viewer when facing sideways is drawn in `wings_front`.
- The back layers are outside the clothes, so they appear over the clothes when seen from behind. Clothes do not need holes.
- They have no art per body shape. Differences in the base position between body shapes are adjusted with the `offsets` of the body.
- Only `default_pose` art is required. In other poses only the base moves. Provide art for poses where they should sway, and for poses such as `sit` where the outline changes.
- They have no regions, so overlaps with clothes are not validated.

### Handheld items

- Items in the right hand are `held_right`, and items in the left hand are `held_left`. Left and right are from the character's own point of view.
- A one-handed item occupies only the `grip_*` of its own side. A two-handed item is `held_right` and occupies `grip_right` and `grip_left`. A greatsword and a shield therefore cannot be held at the same time.
- Because the overlap differs between left and right, the same sword needs separate components for the right and left hands.
- Art in front of the body is drawn in `held_front`, and art behind it in `held_back`. When facing sideways, the hand nearer the viewer uses `held_front`.
- Do not draw the parts hidden by the gripping fingers.
- Items follow the movement of the hand through the `offsets` of the body. Two-handed items follow the right hand.
- In a `Mirror` direction, left and right are flipped, so a weapon also appears in the opposite hand. Views that need to avoid this use `Layers` instead of `Mirror`.

### Carried items

- Bags, quivers, and swords or shields hung on the back are `carried` and attach to the `back` slot of the body.
- The main part is drawn in `carry_back` and the shoulder straps in `carry_front`. Both are outside the clothes.
- They have no art per body shape. Bags whose straps should follow the body shape, and items worn at the waist, are made as `clothes` with empty `regions`.
- A sword in the hand and a sword on the back are separate components, and drawing or sheathing is expressed by swapping them.
- Overlaps with wings and tails are not validated.

### Clothes and hats

Clothes reach up to the neck, and anything that covers the head is `headwear`. A lowered hood is drawn as part of the clothes, and a raised hood is a separate `headwear`.

## 5. Shapes and areas

### Shapes

A **shape** is an agreement on the outline of a kind. A shape of the kind `body` is called a body shape, and one of the kind `head` a head shape.

```yaml
# Body shape
id: slim
rig: "@charasprite/base/humanoid"
kind: body  # the kind whose components can satisfy it
templates:  # optional
  "@charasprite/base/humanoid-quarter-48-48": {}  # pose → direction → reference outline, written as a mask
```

Shapes mean the same thing in every view.
Create separate shapes only for differences that require the parts that fit that kind to be redrawn: clothes for body shapes, and faces, hair, hats, animal ears and so on for head shapes.
The namespace of a shape is that of whoever defined the standard, not of the author of a body or head.
Shapes of every kind are in `shapes/`, so their names must be unique in the package even if their kinds differ.

```yaml
# Head shape
id: round
rig: "@charasprite/base/humanoid"
kind: head
```

Components of other packages that satisfy a shape must match its templates (chapter 10). Within the same series, changes to a shape therefore follow these rules.

| Change | Compatible |
|---|---|
| Changing `rig` or `kind` | No |
| Adding a template, for any view, pose or direction | No. Components drawn without it may not match |
| Changing the outline of a template | No. Components that matched it no longer do |
| Removing a template | Yes. Less is checked |

- Templates are compared by the outline on the canvas in each frame. Renaming their drawings, or cutting them differently with another `at`, is not a change.
- Decide the templates before publishing a shape. To add or correct one later, publish a new shape with another ID, or a new series.

### Areas

An **area** is a part of a component with one meaning and one color, such as the outline, the cloth or the buttons.
Art does not contain colors. Each pixel holds the index of an area, and `areas` gives the meaning of the index.

```yaml
# areas of a component
1: {name: outline, color: "#1C2748"}
2: {name: cloth,   color: "#4A6BA8"}
3: {name: neck,    shared: skin}  # a shared color of the rig
```

- An index is one character: `1` to `9`, then `a` to `z`. There can be up to 35 areas. `0` is not used. Indices do not have to be consecutive.
- An index means the same thing in every view, pose, direction and extra art of the component.
- `name` uses only lowercase ASCII letters, digits, `-` and `_`, and is unique within the component. Looks choose colors by this name.
- Each area has either `color` or `shared`. `color` is used unless the look changes it. `shared` is the name of a shared color of the rig, and follows the whole character.
- Do not make an area for a shadow. Shadows are written separately (chapter 6), and their colors are calculated.

Within the same series, the following changes to `areas` are compatible.

| Change | Compatible |
|---|---|
| Adding an area at an index that is not used | Yes |
| Changing `color` | Yes |
| Removing an area, or changing its index or `name` | No. Extra art refers to the index, and looks to the name |
| Changing `shared`, or switching between `color` and `shared` | No |

## 6. Components

`kind`, `wear`, `areas` and `shapes` mean the same thing in every view.
Art is written per view in `views`. A component does not have to support every view.
All of the following examples are for the humanoid and quarter view of chapter 4. The names of kinds and layers depend on the rig and view.
The coat and cap are in the package `@alice/winter-clothes`, and the coat's side view art is in `@bob/side-arts`. The others are in `@bob/bodies`.

### Bodies

```yaml
id: body-a
rig: "@charasprite/base/humanoid"
kind: body
shapes: ["@bob/bodies/slim", "@charasprite/base/slim"]  # body shapes it satisfies, in order of preference
areas:
  1: {name: outline, shared: skin_outline}
  2: {name: skin,    shared: skin}
views:
  "@charasprite/base/humanoid-quarter-48-48":
    parts:
      - layer: body
        art:
          stand:
            Down:  {name: stand/down, at: [[16, 20]]}  # body-a/stand/down/0.pixels.txt
            Up:    {name: stand/up, at: [[16, 20]]}
            Right: {name: stand/right, at: [[16, 20]]}
          walk:
            Down:
              name: walk/down
              order: [0, 1, 2, 1]  # the number of the drawing for each frame of the pose
              at: [[16, 20], [16, 19], [16, 20], [16, 19]]
            Up: {name: walk/down, order: [2, 1, 0, 1], at: [[16, 20], [16, 19], [16, 20], [16, 19]]}
            # Right
          # "sit"
    offsets:  # slot → pose → direction → how many pixels to move the child, for each frame
      head:  # offset from neck; children of the head move with it
        stand: {Down: [[0, 0]], Up: [[0, 0]], Right: [[0, 0]]}
        sit:   {Down: [[0, 4]], Up: [[0, 4]], Right: [[0, 4]]}
        walk:  {Down: [[0, 0], [0, -1], [0, 0], [0, -1]]}  # Up, Right
      tail:  # offset from the slot's anchor
        stand: {Down: [[0, 0]], Up: [[0, 0]], Right: [[-4, 0]]}
        # other poses
      right_hand:
        walk: {Down: [[0, 0], [0, -2], [0, 0], [0, 1]]}  # Up, Right
        # other poses
      # "wings", "left_hand" and "back" have the same structure. "outfit" has no offset, so it is omitted
```

`shapes` is required for kinds that another kind refers to in `fits`, and optional for the others. Every shape in it must be for the component's own kind.

### Heads

```yaml
id: head-a
rig: "@charasprite/base/humanoid"
kind: head
shapes: ["@charasprite/base/round"]  # head shapes it satisfies, in order of preference
areas:
  1: {name: outline, shared: skin_outline}
  2: {name: skin,    shared: skin}
views:
  "@charasprite/base/humanoid-quarter-48-48":
    parts:
      - layer: head
        art:
          stand:
            Down:  {name: stand/down, at: [[16, 6]]}
            Up:    {name: stand/up, at: [[16, 6]]}
            Right: {name: stand/right, at: [[16, 6]]}
```

### Clothes

```yaml
id: coat
rig: "@charasprite/base/humanoid"
kind: clothes
wear: {tier: outer, regions: [torso, arms, legs]}
areas:
  1: {name: outline, color: "#1C2748"}
  2: {name: cloth,   color: "#4A6BA8"}
  3: {name: button,  color: "#E2D2B4"}
views:
  "@charasprite/base/humanoid-quarter-48-48":
    - shapes: ["@charasprite/base/slim", "@bob/bodies/slim"]  # body shapes that use this art
      parts:
        - {layer: clothes_back, art: {}}  # all poses
        - layer: clothes_front
          elevation: 4  # optional; used only by Computed shadows
          art:
            stand:
              Down:  {name: stand/down, at: [[20, 24]]}
              Up:    Hidden  # drawn in clothes_back
              Right: {name: stand/right, at: [[21, 24]]}
            # other poses
# Optional. license overrides the package's, and credits are added to the package's
credits: [{name: Carol, url: "https://example.org", note: Original art}]
```

Clothes do not have to support every body shape.

### Hair

```yaml
id: ponytail
rig: "@charasprite/base/humanoid"
kind: hair
areas:
  1: {name: outline, color: "#2E1A16"}
  2: {name: hair, color: "#7E4C2C"}
views:
  "@charasprite/base/humanoid-quarter-48-48":
    - shapes: ["@charasprite/base/round"]
      parts: []  # normal art
      states:  # optional; replaces parts entirely
        pressed:
          parts:
            - {layer: hair_front, art: {}}  # front hair pressed down
            - {layer: hair_outer, art: {}}  # hair coming out of the hat
```

Faces are written in the same way. They do not have to support every head shape.

### Animal ears and horns

```yaml
id: cat-ears
rig: "@charasprite/base/humanoid"
kind: head_feature
areas:
  1: {name: outline, color: "#2E1A16"}
  2: {name: fur, color: "#7E4C2C"}
views:
  "@charasprite/base/humanoid-quarter-48-48":
    - shapes: ["@charasprite/base/round"]
      parts:
        - {layer: feature_front, art: {}}  # ears seen from the front
        - {layer: feature_back,  art: {}}  # ears seen from behind
      states:  # optional
        pressed: {parts: []}  # ears folded down under a hat
```

The fur color is not linked to the hair automatically. To match them, set the same colors on both.
If a direction does not need art in both layers, set one of them to `Hidden`.

### Tails and wings

```yaml
id: cat-tail
rig: "@charasprite/base/humanoid"
kind: tail
areas:
  1: {name: outline, color: "#2E1A16"}
  2: {name: fur, color: "#7E4C2C"}
views:
  "@charasprite/base/humanoid-quarter-48-48":
    parts:
      - layer: tail_back
        art:
          stand: {}  # all directions
          walk:  {}  # optional; swaying tail
    states:  # optional
      tucked: {parts: []}  # only the tip coming out from the hem of the clothes
```

Wings are written in the same form with `kind: wings`.
Clothes that hide a tail or wings specify it with `covers`, as hats do. A long coat is written as follows.

```yaml
covers:
  - {target: tail, state: tucked, mask: {Fallback: Full}}
  - {target: wings, mask: {Always: Full}}
```

### Weapons, shields and bags

```yaml
id: greatsword
rig: "@charasprite/base/humanoid"
kind: held_right
wear: {tier: outer, regions: [grip_right, grip_left]}  # held with both hands
areas:
  1: {name: outline, color: "#38404C"}
  2: {name: blade,   color: "#A4B0BE"}
  3: {name: grip,    color: "#8A6036"}
views:
  "@charasprite/base/humanoid-quarter-48-48":
    parts:
      - layer: held_front
        art:
          stand:
            Down: {name: stand/down, at: [[10, -10]]}
            # Up, Right
```

A shield uses `kind: held_left` and `regions: [grip_left]`. A bag uses `kind: carried` and does not write `wear`.

### Hats

```yaml
id: cap
rig: "@charasprite/base/humanoid"
kind: headwear
wear: {tier: outer, regions: [head]}
areas: {1: {name: cloth, color: "#B34F5C"}}
views:
  "@charasprite/base/humanoid-quarter-48-48":
    - shapes: ["@charasprite/base/round"]
      parts: []  # art for hat_front and hat_back
      covers:
        - target: hair
          state: pressed
          mask:
            Fallback:
              Grid:
                stand:
                  Down:  {name: stand/down/mask, at: [[12, 4]]}  # erases the parts written with "#"
                  Up:    {name: stand/up/mask, at: [[12, 4]]}
                  Right: {name: stand/right/mask, at: [[12, 4]]}
        - target: head_feature
          state: pressed
          mask: {Fallback: {Grid: {}}}  # erases the parts that fit inside the hat
```

If `head_feature` is not written in `covers`, only the parts of animal ears and horns that stick out of the hat are visible.
A hood that hides everything specifies `mask: {Always: Full}`.

### Extra art

Adds art for another view without changing the component. It can also be added to other people's components.

```yaml
id: coat-side
component: "@alice/winter-clothes/coat"
view: "@charasprite/base/humanoid-side"
art:
  - shapes: ["@charasprite/base/slim"]
    parts: []  # side view art
# Optional. license and credits work as in components
```

- The kind, tier, regions and areas are those of the original component and cannot be changed.
- The drawings are in the folder next to the extra art, such as `arts/coat-side/`, and use the indices of the original component's `areas`. No areas can be added.
- The package's `dependencies` lists the packages of the component and the view.
- It can also provide alternative art for a view that the original component already has.

### Compatible changes to components

Looks and the extra art of other packages refer to a component, and its author cannot see or fix them. Within the same series, every look that was valid must therefore stay valid and drawable, in the same poses. How it looks can change.

| Change to a component | Compatible |
|---|---|
| Changing `rig` or `kind` | No. It no longer fits the slots it is in, and extra art was drawn for its kind |
| Changing the `tier` of `wear` | No. The order in the slot becomes wrong |
| Adding to the `regions` of `wear` | No. It can conflict with what is worn with it |
| Removing from the `regions` of `wear` | Yes |
| Changing `areas` | As in chapter 5 |
| Adding to the end of `shapes` | Yes |
| Any other change to `shapes`: removing, reordering, or adding before an existing one | No. What is worn over it uses other art, or has none |
| Adding a view, or art for another shape in a view | Yes |
| Removing a view, or the art for a shape in a view | No. It can no longer be drawn there |
| Adding a pose to the art | Yes |
| Removing a pose from the art of a `by_pose` component | No. The whole character falls back to another pose (chapter 3) |
| Removing a pose from the art of other components | Yes. `default_pose` is drawn instead |
| Changing drawings, `parts`, `states`, `covers` or `offsets` in other ways | Yes. Only the appearance changes |
| Changing `license` or `credits` | Yes. Versions already published keep theirs |

For extra art, changing `component` or `view` is not compatible, because looks choose it for that component and view. Its `art` follows the same rules as the art of a component in one view.

- Art is compared for each view and shape, not by its place in the list. Moving a shape to another item of the list is compatible if the shape still has the same poses.
- A tool can determine all of these by comparing the two versions. It cannot tell whether a component still shows the same thing. Turning a coat into a dress under the same ID changes its meaning, and is not allowed either (chapter 1).

### Writing art

| Form | Kinds that use it |
|---|---|
| A map: `{parts: [...], ...}` | Kinds without `fits` |
| A list of maps with `shapes`: `[{shapes: [...], parts: [...], ...}]` | Kinds with `fits`, even if there is only one item. The shapes are for the kind given there |

Shapes that can share the same art are grouped in `shapes`. Within one art definition, the same shape cannot be written for more than one piece of art.

### Drawings

Drawings are not written in components. They are plain text files in the folder with the same name next to the YAML file, and the art says which one to use and where to place it.

```yaml
# in components/coat.chara-component.yaml: art for the directions of one pose
Down: {name: stand/down, at: [[20, 24]]}
Up: Hidden
```

| Form in the art | Meaning |
|---|---|
| `{name, order, at}` | Shows the drawings of one folder |
| `Hidden` | Draws nothing. In a mask, it means "erase nothing" |

| Field | Meaning |
|---|---|
| `name` | The folder of the drawings, from the folder next to the file. In `components/coat.chara-component.yaml`, `stand/down` is `components/coat/stand/down/`. Drawings of other files cannot be used |
| `order` | The number of the drawing for each frame of the pose. When omitted, the drawings are used in order from 0, and a drawing that is alone in its folder is used for all frames |
| `at` | The canvas position of the top-left corner of the drawing, for each frame of the pose. `[[0, 0]]` when omitted |

- `order` and `at` have as many items as the pose has frames in the view. If there is only one, it is used for all of them.
- The same number can be written many times in `order`, and `at` follows the frames, not the numbers. The same drawing can therefore be shown at different positions, and other directions or poses can use the same folder.
- Without `order`, the number of drawings in the folder must be 1 or the frame count of the pose.

`components/coat/stand/down/` contains the following files. `0` is the number of the drawing.

| File | Contents |
|---|---|
| `0.pixels.txt` | The index of the area of each pixel |
| `0.shade.txt` | Optional. Depth of the shadow on the component itself. It has the same size as the pixels, and can be written only where there is a pixel |
| `0.cast.txt` | Optional. Depth of the shadow that falls on what is behind the component. It can be larger than the pixels |

```
pixels        shade         cast
.111111.      ........      ........
12223221      .....11.      ........
12223221      ....112.      ........
.111111.      ........      1......1
                            .111111.
```

- Shadows are not mentioned in the art. They are used if the files exist. A shadow without pixels of the same number is an error.
- Shadows are needed only for `Drawn` shadows (chapter 7), so they are not read otherwise. A package can leave them out.
- The numbers start at 0 and have no gaps. They are written without leading zeros, as in `10.pixels.txt`.
- `at` applies to all three files. If a cast shadow extends to the left of or above the pixels, add empty columns or rows to the pixels and the shade so that the corners match.
- A folder without a YAML file of the same name next to it is an error.
- Folders use the same characters as names in IDs. The recommended folder is `<pose>/<direction>`, as in `walk/down`. Where a pose and direction has more drawings, such as for a state or a mask, put them in a folder inside it, as in `stand/down/pressed` and `stand/down/mask`. This is only a recommendation: `name` is always written, and can point to any folder of the file.
- Drawings have no ID and can be renamed or changed freely, so they are not part of the compatibility of a package. The exception is the outlines of templates (chapter 5).

Each file is a **grid**: one character per pixel and one line per row, with nothing else in the file.
Write only the part that is drawn, without empty rows and columns around it.

- `.` is empty: transparent, or no shadow.
- Every row has the same number of characters. Spaces, empty lines and comments cannot be used.
- Depths are `1` to `9`. `1` is a shadow, and a shadow inside a shadow is `2`, which is darker. `0` cannot be used.
- Draw the pixels as they look without shadows, and write shadows in the other files.
- `at` can be negative, and grids can extend beyond the canvas.
- `at` is the position before offsets are added. To move a child in each frame, use the parent's `offsets`.
- A cast shadow falls only on other components. Where parts of the same component overlap, use shade.
- `Mirror` directions are flipped horizontally around the center line of the canvas, with their shadows. The left edge of a grid of width `w` becomes `canvas width - at.x - w`.
- Each pose that is written needs every direction except `Mirror` ones. `Mirror` directions can optionally be overridden.
- `offsets` are lists of positions, one for each frame of the pose. As with `at`, a single one is used for all of them.
- If a slot is omitted from `offsets`, it has no offset. A slot that is written needs the same poses and directions as the art.

A mask (`Grid` in `covers`) and a template of a shape use drawings in the same way. A template of `shapes/slim.chara-shape.yaml` is in `shapes/slim/`. Those drawings have only pixels, written with `#` instead of indices.
A mask is moved by the same offset as its owner. Nothing outside the grid is erased.

### Masks and states

| `mask` | Behavior |
|---|---|
| `Fallback: ...` | Erases only when the target has no art for `state` |
| `Always: ...` | Always erases |

- The mask is `Grid` (erases the parts written with `#`) or `Full` (erases everything). The `cast` of the target is erased in the same places.
- `state` can be omitted. When it is omitted, use `Always`.
- The targets are components of the `target` kind and their children. A component never erases itself or its own children.
- Between worn items, only items further inside are targets. An item is further inside if its tier is lower, or if it was put on earlier in the same tier of the same slot.

## 7. Characters and looks

A character says what it can wear, and a look says what it wears. A character is written mainly by hand and seldom changes. Looks are written mainly by tools and games, and one character can have any number of them. Data saved by a game can have the same form as a look.

```yaml
# charasprite.yaml
format: 1
dependencies:  # packages that the characters can use, and the lowest versions needed
  "@charasprite/base": "1.0.0"  # listed because `arts` in a look refers to its view
  "@bob/bodies": "2.1.0"
  "@alice/winter-clothes": "1.2.0"
  "@bob/side-arts": "1.0.0"
```

```yaml
# hero.chara.yaml
format: 1
components:
  - "@bob/bodies"                  # every component in the package
  - "@alice/winter-clothes/cap"    # only this one
  - "@alice/winter-clothes/shirt"
  - "@alice/winter-clothes/pants"
  - "@alice/winter-clothes/coat"
  - "@alice/winter-clothes/backpack"
colors: {skin: "#BD7C54", skin_outline: "#5A3022"}  # shared colors of the rig, the same in every look
default: hero-winter  # the look to show first
```

```yaml
# hero-winter.chara-look.yaml
format: 1
character: hero
root:
  component: "@bob/bodies/body-a"
  slots:
    head:
      - component: "@bob/bodies/head-a"
        slots:
          face:     [{component: "@bob/bodies/face-a"}]
          hair:     [{component: "@bob/bodies/ponytail"}]
          features: [{component: "@bob/bodies/cat-ears"}]
          headwear: [{component: "@alice/winter-clothes/cap"}]
    outfit:
      - {component: "@alice/winter-clothes/shirt"}
      - {component: "@alice/winter-clothes/pants"}
      - component: "@alice/winter-clothes/coat"
        colors: {outline: "#4A1B22", cloth: "#B34F5C"}  # name of the area → color
        arts: {"@charasprite/base/humanoid-side": "@bob/side-arts/coat-side"}  # extra art to use
    tail: [{component: "@bob/bodies/cat-tail"}]
    right_hand: [{component: "@bob/bodies/greatsword"}]
    back: [{component: "@alice/winter-clothes/backpack"}]
```

### Project

- `dependencies` lists every package that the characters and looks reference directly, in the same form as in `chara-package.yaml`. An ID of a package that is not listed is an error, because its series cannot be determined. The package of the rig is not listed unless its data is referenced, such as a view in `arts`. Its series follows from the `dependencies` of the package that contains the root component.
- A package that no look uses can be listed too, so that editing tools can offer its components.

### Character

- `components` lists what its looks can use. `@namespace/package` stands for every component in the package, including those added in later versions, and `@namespace/package/name` for one component. It is not empty.
- Every component of a look must be in it, including the root. If it has only one body, for example, every look has that body.
- It does not say where a component is attached, because the rig decides that. It does not limit extra art, which only adds a way to draw a component.
- `colors` fixes shared colors of the rig. A look cannot change them.
- `default` is the name of one of its looks. A character cannot be drawn without a look.

### Look

- `character` is the name of the character, which is its file name without `.chara.yaml`.
- The rig of a look is the `rig` of the component at `root`, so it is not written. Every other component must belong to the same rig.
- `colors` of a component changes the colors of its areas. An area that is not written keeps its `color`. An area with `shared` cannot be written.
- `colors` of the look, next to `root`, changes the shared colors of the rig that the character does not fix. One that is written in neither keeps the color in the rig.

### Choosing the art

1. If `arts` has an entry for the view, use that extra art.
2. Otherwise, use the art in the component's `views`.
3. If there is neither, the component cannot be drawn in that view.

Components left out by the view's `omits` are skipped before this choice.

Installed extra art is never chosen automatically. This prevents the appearance from changing between environments.
An editing tool may write the entry automatically if only one extra art is available.

### Display settings

The view, pose, direction, elapsed time and shadow are not saved in the look. They are passed when displaying the character.

```yaml
view: "@charasprite/base/humanoid-quarter-48-48"
pose: walk
direction: Left
time_ms: 240
shadow: Drawn  # when omitted
# shadow: {Computed: {light: [-1, -1, 2], depth: 1}}
# shadow: Off
```

If the project has the package of `view` in `dependencies`, the view is taken from that series. Otherwise it is taken from the latest series that depends on the rig of the look, or that contains it.

`shadow` chooses one way of drawing shadows for the whole character. The two ways are never mixed, and the data for the other way is ignored.

| `shadow` | Shadows on the character | Ground shadow |
|---|---|---|
| `Drawn` | `shade` and `cast`, as drawn in the art. A component without them adds no shadow | Drawn |
| `Computed` | Shadows between components, calculated from `elevation` and `light`. There is no shading within a component | Drawn |
| `Off` | None | None |

`light` points to where the light comes from: right, down and toward the viewer are positive, so the example is lit from the upper left. The third number must be at least 1. `depth` is the depth of every calculated shadow.

## 8. Rendering steps

1. For each component, choose the art for the selected view. For a component with `fits`, find the nearest component of that kind above it, go through its `shapes` from the first, and choose the first matching art.
2. If the requested pose is not supported, replace it with its `fallback` pose (chapter 3). From here on, use the replacement pose and its frames.
3. Determine the states of hair, animal ears, tails and so on from the `covers` of hats and clothes. If there are several, use the outermost. Compare tiers, and within the same tier, treat the one later in tree order as further outside.
4. Choose pictures from the state, pose, direction and frame. If the pose is missing, use `default_pose` (within state art, the `default_pose` of that state). For `Mirror` directions, flip the pictures, masks and offsets frame by frame.
5. Replace each index with the color of its area: the shared color, the color chosen by the look, or the `color` of the area.
6. Erase with masks.
7. Add offsets from parent to child, then stack in layer order and, within a layer, in tree order (parent, its children, next sibling). Slots are visited in name order. `Reversed` layers use the reverse order. Multiple pictures that one component has in the same layer are always drawn in the order written.
8. Determine the depth of the shadow on each visible pixel, as described below, and calculate its color.
9. Output the ground shadow as a separate image. It is an ellipse centered on `ground`, as wide as the body, and does not depend on the light. If the view has no `ground`, or `shadow` is `Off`, there is no ground shadow.

If the results up to step 8 (colors and depths) are passed on, the shadow colors can also be calculated in a shader in the game.

### Depth of shadows

- `Drawn`: the depth is the `shade` of the visible pixel, plus the `cast` of every picture of another component that is drawn in front of it. For example, a `cast` of 1 over a `shade` of 1 gives 2.
- `Computed`: a pixel is in shadow if another component with a larger `elevation` lies toward the light. For a difference in elevation `h`, look at the position moved by `light.x / light.z * h` and `light.y / light.z * h`, each rounded to the nearest pixel. The depth in shadow is always `depth`, even where several shadows overlap.
- In `Mirror` directions, `Drawn` shadows are flipped with the art. The `light` of `Computed` is not, so the shadows fall the same way in every direction.

### Color of shadows

The color is calculated from the color of the area and the depth. For each step of depth, multiply the channels as follows and round to the nearest integer.

| Channel | Factor |
|---|---|
| Red | 180 / 256 |
| Green | 170 / 256 |
| Blue | 190 / 256 |

Each step is darker and slightly closer to blue. For example, `#B34F5C` becomes `#7E3444` at depth 1 and `#592332` at depth 2. The factors are provisional and may change before publishing.

### Output area

- Parts that extend beyond the canvas are not cut off.
- The output size is decided per view. It is the smallest rectangle that contains the canvas, the art for all exported poses, directions and frames, and the ground shadow. The size does not change between frames.
- The name of the pose actually used is output with the image.
- If the view has `ground`, its position within the image is also output with it. This lets the feet be aligned even when the size changes.
- To fix the size, specify an area to crop to. It can be chosen by name from the view's `crops`.

## 9. Operations

| Operation | Behavior |
|---|---|
| `attach` | Puts an item on at the position that fits its tier (outermost within the same tier). Fails on a conflict and returns the list of conflicting items |
| `wear` | Takes off conflicting clothes, puts the item on, and returns the clothes taken off |
| `detach` | Removes a component with its children. Cannot remove from a required slot |
| `insert` / `reorder` | Specifies a position, as long as the tier order is kept |
| `replace` | Swaps in a component of the same kind. Keeps the children, and the colors of areas with the same name |
| `set_color` / `reset_color` | Changes or resets the color of an area of a component |
| `set_shared_color` / `reset_shared_color` | Changes or resets a color shared by the whole character, such as skin. Fails if the character fixes it |
| `set_art` / `reset_art` | Selects or resets the extra art used for each view |
| `check_view` | Returns the components that cannot be drawn in the view, with the reasons. Also returns the poses that will be drawn in a replacement pose, and the components that cause it, the components left out by `omits`, and the components without `Drawn` shadows. The contents of shadows are checked separately |

- When an operation fails, nothing changes.
- Operations change the look, never the character. They check only the rules of the rig and what the character can use. They do not fail because art is missing or shapes do not match.
- There are two reasons a component cannot be drawn: "no art for the view" and "shape does not match". The latter also gives the kind in `fits`, such as "body shape does not match". If there is even one, that view is not drawn. Being drawn in a replacement pose is not one of these reasons.
- `replace` does not keep the `arts` entries.

## 10. Validation

| Target | What to check |
|---|---|
| Package | The ID, `format`, `license` and `credits` are valid |
| | Dependencies are present, their versions are sufficient, and they are not circular |
| | It references only data in itself and in the packages listed directly in `dependencies` |
| | The `id` and the series of `version` in `chara-package.yaml` match the folder path under `packages/` |
| | Except in `chara-package.yaml`, `id` contains only a name and matches the file name, and the file name ends as its folder requires, such as `.chara-component.yaml` in `components/` |
| Lowest versions | The package is also valid with the lowest versions that satisfy `dependencies`. Checked by a tool before publishing ([`registry.md`](registry.md), chapter 5), not when loading |
| File | Paths do not leave the package (`..`, absolute paths, links) |
| | File sizes, the number of files and the tree depth are within limits |
| Update | Compared with the published version of the same series, no IDs are removed, changes to rigs, views, shapes, components and extra art are compatible, and packages in `dependencies` stay in the same series. Checked by a tool before publishing, not when loading |
| Rig | Everything referred to by name exists |
| | The names of poses, shared colors, tiers, regions, kinds, slots and states use only lowercase ASCII letters, digits, `-` and `_` |
| | Required slots are not circular |
| | `default_pose` has no `fallback`, and `fallback` is not circular |
| | Kinds with `fits` can be placed only under the kind given there |
| View | The rig exists, `poses` has every pose without `fallback`, and it has no pose that is not in the rig |
| | The names of layers and `crops` use only lowercase ASCII letters, digits, `-` and `_` |
| | With `default_pose_only`, `poses` has only `default_pose` |
| | The kinds in `omits` exist in the rig, are not duplicated, and are neither the `root` nor the `head` kind |
| | The size and position of each area in `crops` are within limits, and `Neck` is used only with `neck` |
| | The kinds and slots in `anchors` exist in the rig |
| | `neck` is present if the rig has `head`, and absent otherwise |
| | The directions are allowed by the style, and each `Mirror` refers to a direction with `Layers` |
| | All `Layers` have the same set of names, and `elevation` never decreases from back to front |
| | `frames` is at least 1, and if it is 2 or more, `frame_ms` is also at least 1 |
| | `default_pose` has one frame, and `anchors`, `ground` and `neck` (if present) are inside the canvas. Without `ground`, no pose overrides it |
| Shape | The rig exists and has the `kind` |
| Component | It has the fields that match the settings of its kind |
| | If a kind refers to its kind in `fits`, it has at least one entry in `shapes`. All entries belong to the same rig and are for its kind |
| | The tier and regions are within the `tiers` and `wearable` of the kind |
| | The names of `areas` use only lowercase ASCII letters, digits, `-` and `_` |
| | The indices and names of `areas` are not duplicated, and each area has either `color` or `shared` |
| | `shared` exists in the `shared_colors` of the rig |
| | Warn if an area is not used in the art |
| Art (`views`, extra art) | The view and the component belong to the same rig |
| | The view does not have the kind in `omits` |
| | The layers exist in the view, and the art is a list with `shapes` if the kind has `fits`, and a map without `shapes` otherwise |
| | `shapes` is not empty, its shapes are for the kind in `fits`, and no shape is duplicated within one art definition |
| | Required poses, directions and frame counts are complete, and there is no pose that is not in the view |
| | In `by_pose` components, each pose with `fallback` that is written is present in all `parts` and in all slots of `offsets` |
| | The `target` and `state` in `covers` exist in the rig |
| Project | The dependencies are present and their versions are sufficient |
| Character | `components` is not empty, and its packages and components exist |
| | `default` is a look of this character |
| | The colors are valid |
| Look | The character exists, every component is in its `components`, and no color that it fixes is changed |
| | Every component belongs to the rig of the root component, and the root is of the `root` kind |
| | The kinds and counts in slots, and the colors, are valid |
| | No "tier × region" is duplicated under the same parent, and each slot is in tier order |
| | The extra art in `arts` is for that component and that view |
| Rendering | Every component has art for the selected view, and the shapes match |
| Grid | Every folder of drawings has its YAML file, the folders and file names are valid, the numbers have no gaps, every drawing that the art uses exists, and shadows have pixels of the same number. Warn if a drawing is not used |
| | Every row has the same number of characters, and the size is within limits |
| | Every index in the pixels is in `areas`. Masks and templates use only `#`, and have no shadows |
| | The number of items in `order`, `at` and each list in `offsets` is 1 or the frame count of the pose. Without `order`, so is the number of drawings |
| | `at` and the output area are within limits |
| | If there are `templates`, the outlines of the components that satisfy the shape match them |
| Shadow | It contains only depths. The shade has the same size as the pixels, and is empty where there is no pixel. Checked by a tool before publishing and when the shadow is first read, not when loading |

## 11. Credits output

A list of authors, licenses and sources is made from the components, extra art and shapes used in a look.
When exporting images, only the art used in that view is included.
When exporting PNG files, `credits.txt` is written to the same place.

## 12. What to settle before publishing

Compatible additions are possible after publishing. Removals, renames and changes of meaning need a new major version, which separates components made for the old and new versions (chapter 2). Settle the following first.

| Data | What to settle |
|---|---|
| Rig | `root`, `head`, `One` slots, poses without `fallback`, the order of tiers, and the `by_pose` and `fits` settings |
| Shape | `kind`, and every template |
| Component | `kind`, the tier and regions, the order of `shapes`, and the index and name of each area |
| View | Directions other than `Mirror`, the order of existing layers, `canvas`, `ground`, `neck`, the positions of `anchors`, frame counts, `omits`, and `default_pose_only` |

Kinds, slots, tiers, regions, states, shared colors and poses with `fallback` can be added later, so add them when they are needed.
A rig affects every view, so decide it with particular care.
Views, shapes, components and extra art can be added later by anyone.

## 13. Out of scope

- Hair deformed by hats
- Heights for each pixel, and shading calculated from them. These could be added later as another grid
- Formats for importing and exporting art, such as PNG files
- Events such as hit detection and footsteps
- Determining whether a combination of licenses is lawful, and verifying the identity behind namespaces

## 14. Implementation order

1. IDs, rigs, views, slots, directions, layers, areas and grids, layered clothing, regions
2. Poses and fallback, offsets, shapes
3. Masks, states, frames
4. Package loading, version and compatibility checks, extra art, credits output
5. `Drawn` and `Computed` shadows, ground shadow
