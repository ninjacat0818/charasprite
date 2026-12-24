# charasprite data format specification (draft)

A sprite data format that expresses characters as combinations of components.
Files are written in RON. In the examples, `/* */` marks places where repetition of the same shape is omitted.
Unknown fields, and writing the same key twice in one map, are errors.

## 1. Overview

| Data | Role |
|---|---|
| Package | Unit of distribution. Namespace, license, dependencies |
| Rig | Meaning that does not depend on the viewpoint. Kinds of parts, parent-child rules, how things are worn, pose names |
| View | Appearance from one viewpoint. Style, directions, layers, positions, frames |
| Body type | Agreement on the outline that bodies and clothes follow |
| Head type | Agreement on the outline that heads, faces, hair, hats, animal ears and so on follow. Used only by rigs that have a head |
| Palette | Replacement colors |
| Component | A part such as a body, hair or clothes. Holds its meaning and its art for each view |
| Extra art | Adds art for another view to an existing component |
| Character | A tree of combined components |

```
rig (humanoid)
├─ view (humanoid-quarter) ─ QuarterView art
└─ view (humanoid-side)    ─ SideView art
```

- A view belongs to one rig and has one style.
- Components and characters belong to a rig and mean the same thing in every view.
- Data with different rigs is not compatible. Use separate rigs for different structures, such as humanoids and quadrupeds.
- Rendering uses only the art of the selected view, so art in different styles never mixes.

### ID rules

| Form | Refers to | Example |
|---|---|---|
| `@namespace/package` | A package | `@alice/winter-clothes` |
| `@namespace/package/name` | Data inside a package | `@alice/winter-clothes/coat` |

- The namespace is the person or group that publishes the package.
- `@` is required. The namespace, package and name can use only lowercase ASCII letters, digits, `-` and `_`.
- In `package.ron`, `id` is the full package ID. In every other file that defines data, `id` is only the name, such as `coat`. Its full ID follows from the package that contains the file.
- Always reference data by its full ID, even within the same package.
- The folder inside the package is not part of the ID. Names must be unique within the same type of data in a package. The field that holds a reference determines the type.
- Moving data to another package changes its ID. To move published data, keep the original and add a copy to the other package.
- Never change the meaning of a published ID. Make compatible changes under the same ID, and give breaking changes a new ID (chapter 2).
- Names inside a rig or view (`body`, `walk` and so on) are not IDs, so they are written without a namespace or package.

## 2. Packages

```
winter-clothes/
├─ package.ron
├─ rigs/         *.ron  rigs
├─ views/        *.ron  views
├─ body_types/   *.ron
├─ head_types/   *.ron
├─ palettes/     *.ron
├─ components/   *.ron
├─ arts/         *.ron  extra art
└─ images/       *.png
```

Folders that are not needed can be omitted. Image paths are written from the package root.

```ron
// package.ron
(
  format: 1, // version of the data format
  id: "@alice/winter-clothes",
  version: "1.2.0",
  license: "CC-BY-4.0",
  credits: [(name: "Alice", url: "https://example.com")],
  requires: {"@charasprite/base": "1.0.0", "@bob/bodies": "2.1.0"}, // required versions
)
```

`requires` lists every package whose data is referenced directly. A package needed only by another required package is not listed.

### Versions and compatibility

`version` has the form `major.minor.patch` and is raised according to the change.

| Version to raise | Change |
|---|---|
| Patch | Fixes to mistakes in art or descriptions |
| Minor | Added IDs, and compatible additions to rigs and views |
| Major | Removal of published IDs |

- `requires` gives the lowest version needed. It is satisfied by that version or any later one with the same major version.
- Versions before `1.0.0` are prototypes and promise no compatibility. For them, `requires` is satisfied only when the minor version is also the same.
- A breaking change to a rig or view is made under a new name such as `humanoid-2`, which gives it a new ID. Keep the original ID and add the new one in a minor version of the same package. This way, components for the old and new rigs can be loaded together.
- Chapter 3 defines which changes to rigs and views are compatible.

### Where packages are placed

Packages are placed in a local `packages/` folder next to the character files. The path under it is the package ID.

```
my-characters/
├─ hero.ron                  character
├─ villager.ron              shares the same packages
└─ packages/
   ├─ @charasprite/
   │  └─ base/
   │     ├─ package.ron      id: "@charasprite/base"
   │     └─ rigs/humanoid.ron
   ├─ @bob/
   │  └─ bodies/
   │     ├─ package.ron      id: "@bob/bodies"
   │     └─ components/body-a.ron
   └─ @alice/
      └─ winter-clothes/
         ├─ package.ron      id: "@alice/winter-clothes"
         ├─ components/coat.ron
         └─ images/coat.png
```

- The `id` in `package.ron` must match the folder path under `packages/`.
- Each file defines one piece of data, and its file name without `.ron` must match its `id`. The data with `id: "coat"` is in `coat.ron`.
- Only one version of each package can be placed. Characters that need different versions are kept in separate folders, each with its own `packages/`.

For example, `component: "@alice/winter-clothes/coat"` refers to `packages/@alice/winter-clothes/components/coat.ron`.
Characters contain only IDs, never the paths of packages. How packages are obtained and put in `packages/` is not defined here.

### Loading steps

1. Read the `package.ron` of every package in `packages/` and sort the packages by `requires`.
2. Validate and register rigs, views, body types, head types, palettes, components and extra art, in that order.
3. Exclude only the packages that have problems and the packages that depend on them, and list the reasons.
4. Assemble characters. Report all missing assets together, with the packages they need, which are known from their IDs.

## 3. Rigs and views

This chapter defines the format rules shared by every rig.
The names and numbers of kinds, slots, tiers, regions, states, poses, layers and so on are not fixed by the format. The rig and view data define them.
Chapter 4 gives the concrete definition for humanoids.

### Rigs

The following example is a rig for a slime, which has no head.

```ron
// in the package @carol/slimes
(
  id: "slime",
  poses: {
    "stand": (),
    "jump":  (),
    "squash": (fallback: "stand"), // pose added later
  },
  default_pose: "stand",
  color_groups: {
    "gel":    (size: 4, scope: Character),
    "fabric": (size: 4, scope: Component),
  },
  wear: (
    tiers: ["inner", "outer"], // innermost first
    regions: ["top"],
  ),
  root: "body",
  // head is omitted: head types are not used
  kinds: {
    "body": (by_pose: true, slots: {
      "eyes": (accepts: ["eyes"], count: One),
      "hat":  (accepts: ["hat"], count: Many),
    }),
    "eyes": (),
    "hat": (by_body: true, wearable: ["top"]),
  },
)
```

| Field | Meaning |
|---|---|
| `poses`, `default_pose` | Pose names, and the base pose. `fallback` is the pose used instead when a pose is not supported |
| `color_groups` | Color groups. `size` is the number of colors, and `scope` is the unit that chooses the color (`Character` is shared by the whole character, `Component` is per component) |
| `wear` | Tiers (listed from the innermost) and regions |
| `root` | The kind at the root of the tree. Determines the body type |
| `head` | The kind that determines the head type. Omitted in rigs without a head |
| `kinds` | Component kinds and the slots of each |

Do not write anything that changes with the viewpoint in a rig, such as directions, positions or frames.

### Views

```ron
(
  id: "slime-side",
  rig: "@carol/slimes/slime",
  style: SideView, // QuarterView | Isometric | TopDown | SideView | Portrait
  canvas: (32, 32),
  ground: (16, 30),
  // neck is omitted: the rig has no head
  anchors: { // kind → slot → position of the child's base
    "body": {
      "eyes": (18, 20),
      "hat":  (16, 12),
    },
  },
  directions: {
    Right: Layers([ // rearmost first
      (name: "body", elevation: 0),
      (name: "eyes", elevation: 1),
      (name: "hat",  elevation: 2),
    ]),
    Left: Mirror(Right), // Right flipped horizontally
  },
  poses: {
    "stand": (), // frames: 1 when omitted
    "jump":  (frames: 4, frame_ms: 100, playback: Once), // Loop | Once
    // "squash" is omitted: this view draws it as stand
  },
)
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

There are two ways to show a character's face in a list or a conversation. Both use the same character file, so changes of clothes and colors appear as they are.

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

```ron
(
  id: "humanoid-portrait",
  rig: "@charasprite/base/humanoid",
  style: Portrait,
  canvas: (128, 128),
  // ground is omitted: the feet are not shown
  neck: (64, 88),
  default_pose_only: true,
  omits: ["tail", "wings", "held_right", "held_left", "carried"],
  directions: {
    Down: Layers([ // rearmost first
      (name: "hair_back",     elevation: 0),
      (name: "body",          elevation: 1),
      (name: "clothes",       elevation: 2),
      (name: "head",          elevation: 3),
      (name: "face",          elevation: 4),
      (name: "hair_front",    elevation: 5),
      (name: "feature_front", elevation: 6),
      (name: "hat_front",     elevation: 7),
    ]),
  },
  poses: {"stand": ()},
)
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
| `by_body` | Has art for each body type |
| `by_head` | Has art for each head type. Can be used only when the rig has `head` |
| `wearable` | Has a tier and regions. The value lists the regions it may occupy |
| `tiers` | List of tiers it may use. All tiers when omitted |
| `states` | States that are switched by the influence of other components |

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
- `elevation` is the height toward the viewer, in pixels, and is used to calculate cast shadows.
- With `playback: Loop` the frames repeat, and with `Once` the last frame stays.

### Heads

The following rules apply only when the rig specifies `head`.

- A component of the kind given in `head` is drawn with its base at `neck`. The body writes how far its own neck is from `neck` in the `offsets` of the slot that holds the head.
- There is no type compatibility check between heads and bodies. Head-to-body proportions are not validated either.
- `offsets` move only the position. For poses where the angle of the head changes, such as lying down, provide art for that pose for the head and its children as well.

A rig that omits `head` cannot use `neck`, `by_head`, `head_types`, `ByHead` or head types.
Eyes, mouths and so on are attached directly to slots of `root`.

### Layered clothing and regions

- Across all slots of the same parent, two components cannot occupy the same region in the same tier.
- Within one slot, components are ordered from inner tiers to outer tiers. Within the same tier, the order is free.
- A component with empty `regions` never conflicts with others.

### Compatible changes

Only the following changes can be made to a published rig or view under the same ID. Any change not listed here is treated as breaking.

| Data | Compatible change |
|---|---|
| Rig | Adding a kind |
| | Adding an `Optional` or `Many` slot |
| | Adding a kind to the `accepts` of a slot |
| | Adding a pose with `fallback` |
| | Adding states, color groups, tiers or regions. The order of existing tiers does not change |
| | Adding to the `wearable` and `tiers` of a kind |
| View | Adding a pose with `fallback` |
| | Adding a layer. The order and `elevation` of existing layers do not change |
| | Adding a direction that is a `Mirror` of another direction |
| | Adding `anchors` to a slot that has none |
| | Adding `crops` |

Besides removals, renames and changes of meaning, breaking changes include the following.

- Adding a `One` slot. Existing characters have nothing in it.
- Adding a pose without `fallback`. Existing views, bodies and clothes have no art for it.
- Changing the `size` of a color group. Existing palettes no longer match.
- Changing `canvas`, `ground`, `neck`, the positions of existing `anchors`, or frame counts. Existing art no longer lines up.
- Changing `omits` or `default_pose_only`. Existing art is no longer used, or art is missing.

Additions have the following limits.

- Only the author of a rig or view can change it. To add their own slots, other people create a separate rig.
- Components of a kind added later may not be drawable in older views that have no suitable layer.
- By comparing the old and new definitions, a tool can determine whether a change is compatible, except for changes in the meaning of names.

## 4. Standard humanoid

Definitions of the standard rig `@charasprite/base/humanoid` and the view `@charasprite/base/humanoid-quarter`.
The names and rules in this chapter are only for this humanoid and do not apply to other rigs.

### Humanoid rig

```ron
(
  id: "humanoid",
  poses: {"stand": (), "sit": (), "walk": ()},
  default_pose: "stand",
  color_groups: {
    "skin":   (size: 4, scope: Character),
    "hair":   (size: 4, scope: Component), // also used for the fur of animal ears and tails
    "horn":   (size: 4, scope: Component),
    "scale":  (size: 4, scope: Component), // reptile or dragon scales
    "wing":   (size: 4, scope: Component), // feathers and wing membranes
    "fabric": (size: 4, scope: Component), // also used for leather
    "metal":  (size: 4, scope: Component),
    "wood":   (size: 4, scope: Component),
  },
  wear: (
    tiers: ["underwear", "inner", "middle", "outer"], // innermost first
    regions: [
      "head", "neck", "torso", "arms", "hands", "legs", "feet",
      "grip_right", "grip_left", // inside the hand; gloves use hands
    ],
  ),
  root: "body",
  head: "head", // kind that determines the head type
  kinds: {
    "body": (by_pose: true, slots: {
      "head":   (accepts: ["head"], count: One),
      "outfit": (accepts: ["clothes"], count: Many), // innermost first
      "tail":   (accepts: ["tail"], count: Optional),
      "wings":  (accepts: ["wings"], count: Optional),
      "right_hand": (accepts: ["held_right"], count: Optional),
      "left_hand":  (accepts: ["held_left"], count: Optional),
      "back":       (accepts: ["carried"], count: Many),
    }),
    "head": (slots: {
      "face":     (accepts: ["face"], count: One),
      "hair":     (accepts: ["hair"], count: Optional),
      "features": (accepts: ["head_feature"], count: Many), // animal ears and horns
      "headwear": (accepts: ["headwear"], count: Many),
    }),
    "clothes": (
      by_pose: true, by_body: true,
      wearable: ["neck", "torso", "arms", "hands", "legs", "feet"], // cannot occupy head
      slots: {
        "decoration": (accepts: ["accessory"], count: Many),
      },
    ),
    "headwear": (by_head: true, wearable: ["head", "neck"]),
    "hair": (by_head: true, states: ["pressed", "hooded"]),
    "face": (by_head: true),
    "head_feature": (by_head: true, states: ["pressed", "hooded"]),
    "tail": (states: ["tucked"]),
    "wings": (states: ["folded"]),
    "held_right": (tiers: ["outer"], wearable: ["grip_right", "grip_left"]),
    "held_left":  (tiers: ["outer"], wearable: ["grip_left"]),
    "carried": (),
    "accessory": (),
  },
)
```

### Quarter view

```ron
(
  id: "humanoid-quarter",
  rig: "@charasprite/base/humanoid",
  style: QuarterView, // QuarterView | Isometric | TopDown | SideView | Portrait
  canvas: (64, 64), // area that positions are based on; art may extend beyond it
  ground: (32, 60), // center of the feet
  neck: (32, 24),   // base of the neck; every head is drawn aligned to this position
  anchors: { // kind → slot → position of the child's base
    "body": {
      "tail":  (32, 42),
      "wings": (32, 32),
      "right_hand": (24, 42),
      "left_hand":  (40, 42),
      "back":  (32, 32),
    },
  },
  crops: { // areas for thumbnails and so on
    "face": (origin: Neck, at: (-14, -22), size: (28, 28)),
  },
  directions: {
    Down: Layers([ // rearmost first
      (name: "held_back",     elevation: 0), // handheld items
      (name: "hair_outer",    elevation: 0),
      (name: "hat_back",      elevation: 0),
      (name: "feature_back",  elevation: 0), // animal ears and horns
      (name: "hair_back",     elevation: 0),
      (name: "wings_back",    elevation: 0),
      (name: "tail_back",     elevation: 0),
      (name: "carry_back",    elevation: 0), // items carried on the back
      (name: "clothes_back",  elevation: 1, order: Reversed),
      (name: "body",          elevation: 2),
      (name: "clothes_front", elevation: 3),
      (name: "carry_front",   elevation: 3),
      (name: "tail_front",    elevation: 4),
      (name: "wings_front",   elevation: 4),
      (name: "head",          elevation: 4),
      (name: "face",          elevation: 4),
      (name: "hair_front",    elevation: 5),
      (name: "feature_front", elevation: 6),
      (name: "hat_front",     elevation: 7),
      (name: "held_front",    elevation: 8),
    ]),
    Up: Layers([
      (name: "held_front",    elevation: 0),
      (name: "hat_front",     elevation: 0),
      (name: "feature_front", elevation: 0),
      (name: "hair_front",    elevation: 0),
      (name: "face",          elevation: 1),
      (name: "wings_front",   elevation: 1),
      (name: "tail_front",    elevation: 1),
      (name: "carry_front",   elevation: 1),
      (name: "clothes_front", elevation: 1, order: Reversed),
      (name: "body",          elevation: 2),
      (name: "clothes_back",  elevation: 3),
      (name: "carry_back",    elevation: 4),
      (name: "tail_back",     elevation: 4),
      (name: "wings_back",    elevation: 4),
      (name: "head",          elevation: 4),
      (name: "hair_back",     elevation: 5),
      (name: "feature_back",  elevation: 6),
      (name: "hat_back",      elevation: 7),
      (name: "hair_outer",    elevation: 8),
      (name: "held_back",     elevation: 8),
    ]),
    Right: Layers([ /* same as Down */ ]),
    Left: Mirror(Right), // Right flipped horizontally
  },
  poses: { // ground and directions can be overridden per pose
    "stand": (), // frames: 1 when omitted
    "sit":   (ground: (32, 56)),
    "walk":  (frames: 4, frame_ms: 120, playback: Loop), // Loop | Once
  },
)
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
- They have no art per body type. Differences in the base position between body types are adjusted with the `offsets` of the body.
- Only `default_pose` art is required. In other poses only the base moves. Provide art for poses where they should sway, and for poses such as `sit` where the shape changes.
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
- They have no art per body type. Bags whose straps should follow the body type, and items worn at the waist, are made as `clothes` with empty `regions`.
- A sword in the hand and a sword on the back are separate components, and drawing or sheathing is expressed by swapping them.
- Overlaps with wings and tails are not validated.

### Clothes and hats

Clothes reach up to the neck, and anything that covers the head is `headwear`. A lowered hood is drawn as part of the clothes, and a raised hood is a separate `headwear`.

## 5. Body types, head types and palettes

```ron
// Body type
(
  id: "slim",
  rig: "@charasprite/base/humanoid",
  templates: { // optional
    "@charasprite/base/humanoid-quarter": { /* pose → direction → reference outline */ },
  },
)
```

Body types and head types mean the same thing in every view.
Create separate body types only for differences that require clothes to be redrawn.
The namespace of a body type is that of whoever defined the standard, not of the author of a body.

```ron
// Head type
(
  id: "round",
  rig: "@charasprite/base/humanoid",
  templates: { /* same shape as body types; optional */ },
)
```

Head types are used only by rigs that have `head`.
Create separate head types only for differences that require faces, hair, hats, animal ears and so on to be redrawn.

```ron
// Palette
(
  id: "fabric-red",
  rig: "@charasprite/base/humanoid",
  group: "fabric",
  colors: ["#4A1B22", "#7C2F3A", "#B34F5C", "#E08F9A"], // always darkest first
)
```

## 6. Components

`kind`, `wear`, `colors`, `body_types` and `head_types` mean the same thing in every view.
Art is written per view in `views`. A component does not have to support every view.
All of the following examples are for the humanoid and quarter view of chapter 4. The names of kinds and layers depend on the rig and view.
The coat and cap are in the package `@alice/winter-clothes`, and the coat's side view art is in `@bob/side-arts`. The others are in `@bob/bodies`.

### Bodies

```ron
(
  id: "body-a", rig: "@charasprite/base/humanoid", kind: "body",
  body_types: ["@bob/bodies/slim", "@charasprite/base/slim"], // body types it satisfies, in order of preference
  colors: {"skin": (group: "skin", base: "@charasprite/base/skin-light")},
  views: {
    "@charasprite/base/humanoid-quarter": Common((
      parts: [
        (layer: "body", images: {
          "stand": {
            Down:  Image(path: "images/body_down.png"),
            Up:    Image(path: "images/body_up.png"),
            Right: Image(path: "images/body_right.png"),
          },
          "walk": {
            Down:  Sheet(path: "images/body_walk.png", row: 0),
            Up:    Sheet(path: "images/body_walk.png", row: 1),
            Right: Sheet(path: "images/body_walk.png", row: 2),
          },
          /* "sit" */
        }),
      ],
      offsets: { // how many pixels to move the child
        "head": { // offset from neck; children of the head move with it
          "stand": {Down: Fixed(0, 0), Up: Fixed(0, 0), Right: Fixed(0, 0)},
          "sit":   {Down: Fixed(0, 10), Up: Fixed(0, 10), Right: Fixed(0, 10)},
          "walk":  {Down: Frames([(0, 0), (0, -1), (0, 0), (0, -1)]), /* Up, Right */},
        },
        "tail": { // offset from the slot's anchor
          "stand": {Down: Fixed(0, 0), Up: Fixed(0, 0), Right: Fixed(-4, 0)},
          /* other poses */
        },
        "right_hand": {
          "walk": {Down: Frames([(0, 0), (0, -2), (0, 0), (0, 1)]), /* Up, Right */},
          /* other poses */
        },
        /* "wings", "left_hand" and "back" have the same shape. "outfit" has no offset, so it is omitted */
      },
    )),
  },
)
```

Only the kind given in `root` has `body_types`.

### Heads

```ron
(
  id: "head-a", rig: "@charasprite/base/humanoid", kind: "head",
  head_types: ["@charasprite/base/round"], // head types it satisfies, in order of preference
  colors: {"skin": (group: "skin", base: "@charasprite/base/skin-light")},
  views: {
    "@charasprite/base/humanoid-quarter": Common((
      parts: [
        (layer: "head", images: {
          "stand": {
            Down:  Image(path: "images/head_down.png"),
            Up:    Image(path: "images/head_up.png"),
            Right: Image(path: "images/head_right.png"),
          },
        }),
      ],
    )),
  },
)
```

Only the kind given in `head` has `head_types`.

### Clothes

```ron
(
  id: "coat", rig: "@charasprite/base/humanoid", kind: "clothes",
  wear: (tier: "outer", regions: ["torso", "arms", "legs"]),
  colors: {"main": (group: "fabric", base: "@charasprite/base/fabric-blue")},
  views: {
    "@charasprite/base/humanoid-quarter": ByBody([
      (
        types: ["@charasprite/base/slim", "@bob/bodies/slim"], // body types that use this art
        parts: [
          (layer: "clothes_back", images: { /* all poses */ }),
          (layer: "clothes_front",
           elevation: 4, // optional; casts a shadow on the clothes inside
           images: {
             "stand": {
               Down: Image(path: "images/coat.png", at: (20, 28), normal: "images/coat_n.png"), // normal is optional
               /* Up, Right */
             },
             /* other poses */
           }),
        ],
      ),
    ]),
  },
  // Optional. license overrides the package's, and credits are added to the package's
  credits: [(name: "Carol", url: "https://example.org", note: "Original art")],
)
```

Clothes do not have to support every body type.

### Hair

```ron
(
  id: "ponytail", rig: "@charasprite/base/humanoid", kind: "hair",
  colors: {"main": (group: "hair", base: "@charasprite/base/hair-brown")},
  views: {
    "@charasprite/base/humanoid-quarter": ByHead([
      (
        types: ["@charasprite/base/round"],
        parts: [ /* normal art */ ],
        states: { // optional; replaces parts entirely
          "pressed": (parts: [
            (layer: "hair_front", images: { /* front hair pressed down */ }),
            (layer: "hair_outer", images: { /* hair coming out of the hat */ }),
          ]),
        },
      ),
    ]),
  },
)
```

Faces are also written with `ByHead`. A `by_head` component does not have to support every head type.

### Animal ears and horns

```ron
(
  id: "cat-ears", rig: "@charasprite/base/humanoid", kind: "head_feature",
  colors: {"fur": (group: "hair", base: "@charasprite/base/hair-brown")},
  views: {
    "@charasprite/base/humanoid-quarter": ByHead([
      (
        types: ["@charasprite/base/round"],
        parts: [
          (layer: "feature_front", images: { /* ears seen from the front */ }),
          (layer: "feature_back",  images: { /* ears seen from behind */ }),
        ],
        states: { // optional
          "pressed": (parts: [ /* ears folded down under a hat */ ]),
        },
      ),
    ]),
  },
)
```

The fur color is not linked to the hair automatically. To match them, set the same palette on both.
If a direction does not need art in both layers, set one of them to `Hidden`.

### Tails and wings

```ron
(
  id: "cat-tail", rig: "@charasprite/base/humanoid", kind: "tail",
  colors: {"fur": (group: "hair", base: "@charasprite/base/hair-brown")},
  views: {
    "@charasprite/base/humanoid-quarter": Common((
      parts: [
        (layer: "tail_back", images: {
          "stand": { /* all directions */ },
          "walk":  { /* optional; swaying tail */ },
        }),
      ],
      states: { // optional
        "tucked": (parts: [ /* only the tip coming out from the hem of the clothes */ ]),
      },
    )),
  },
)
```

Wings are written in the same form with `kind: "wings"`.
Clothes that hide a tail or wings specify it with `covers`, as hats do. A long coat is written as follows.

```ron
covers: [
  (target: "tail", state: "tucked", mask: Fallback(Full)),
  (target: "wings", mask: Always(Full)),
]
```

### Weapons, shields and bags

```ron
(
  id: "greatsword", rig: "@charasprite/base/humanoid", kind: "held_right",
  wear: (tier: "outer", regions: ["grip_right", "grip_left"]), // held with both hands
  colors: {
    "blade": (group: "metal", base: "@charasprite/base/metal-steel"),
    "grip":  (group: "wood", base: "@charasprite/base/wood-oak"),
  },
  views: {
    "@charasprite/base/humanoid-quarter": Common((
      parts: [
        (layer: "held_front", images: {
          "stand": {
            Down: Image(path: "images/greatsword.png", at: (18, -12)), // extends above the canvas
            /* Up, Right */
          },
        }),
      ],
    )),
  },
)
```

A shield uses `kind: "held_left"` and `regions: ["grip_left"]`. A bag uses `kind: "carried"` and does not write `wear`.

### Hats

```ron
(
  id: "cap", rig: "@charasprite/base/humanoid", kind: "headwear",
  wear: (tier: "outer", regions: ["head"]),
  views: {
    "@charasprite/base/humanoid-quarter": ByHead([
      (
        types: ["@charasprite/base/round"],
        parts: [ /* art for hat_front and hat_back */ ],
        covers: [
          (target: "hair", state: "pressed",
           mask: Fallback(Images({ /* erases the opaque parts */ }))),
          (target: "head_feature", state: "pressed",
           mask: Fallback(Images({ /* erases the parts that fit inside the hat */ }))),
        ],
      ),
    ]),
  },
)
```

If `head_feature` is not written in `covers`, only the parts of animal ears and horns that stick out of the hat are visible.
A hood that hides everything specifies `mask: Always(Full)`.

### Extra art

Adds art for another view without changing the component. It can also be added to other people's components.

```ron
(
  id: "coat-side",
  component: "@alice/winter-clothes/coat",
  view: "@charasprite/base/humanoid-side",
  art: ByBody([
    (
      types: ["@charasprite/base/slim"],
      parts: [ /* side view art */ ],
    ),
  ]),
  // Optional. license and credits work as in components
)
```

- The kind, tier, regions and colors are those of the original component and cannot be changed.
- The art is drawn in the `base` colors of the original component.
- The package's `requires` lists the packages of the component and the view.
- It can also provide alternative art for a view that the original component already has.

### Writing art

| Form | Kinds that use it |
|---|---|
| `Common(...)` | Kinds with neither `by_body` nor `by_head` |
| `ByBody([(types: [body type], ...)])` | `by_body: true` |
| `ByHead([(types: [head type], ...)])` | `by_head: true` |

`by_body` and `by_head` cannot be specified together.
Types that can share the same art are grouped in `types`. Within one art definition, the same type cannot be written for more than one piece of art.

### Images

| Form | Meaning |
|---|---|
| `Image(path, at, normal)` | A single image. In poses with multiple frames, every frame uses the same image |
| `Sheet(path, row, frame, at, normal)` | Row `row` of a sheet with frames of equal size arranged horizontally. `frame` is the size of a frame, and defaults to the canvas size |
| `Hidden` | Draws nothing. In a mask, it means "erase nothing" |

- `normal` (a normal map) is optional. When omitted, the surface is treated as flat. Red is right, green is up and blue is toward the viewer.
- Images can be any size. `at` is the canvas position of the top-left corner of the image (of the frame, for sheets), and defaults to `(0, 0)`. Negative values and positions that extend beyond the canvas are allowed.
- `at` is the position before offsets are added. It is shared by all frames, so movement per frame is expressed in the art or in the parent's `offsets`.
- `Mirror` directions are flipped horizontally around the center line of the canvas. The left edge of an image of width `w` becomes `canvas width - at.x - w`.
- Mask images are written in the same way and are moved by the same offset as their owner. Nothing outside the image is erased.
- Draw art as it looks without lighting. Do not paint shadows into it.
- Each pose that is written needs every direction except `Mirror` ones. `Mirror` directions can optionally be overridden.
- If a slot is omitted from `offsets`, it has no offset. A slot that is written needs the same poses and directions as the art.

### Masks and states

| `mask` | Behavior |
|---|---|
| `Fallback(...)` | Erases only when the target has no art for `state` |
| `Always(...)` | Always erases |

- The shape is `Images` (erases the opaque parts) or `Full` (erases everything).
- `state` can be omitted. When it is omitted, use `Always`.
- The targets are components of the `target` kind and their children. A component never erases itself or its own children.
- Between worn items, only items further inside are targets. An item is further inside if its tier is lower, or if it was put on earlier in the same tier of the same slot.

## 7. Characters

```ron
(
  format: 1,
  rig: "@charasprite/base/humanoid",
  packages: { // recorded automatically when saving
    "@charasprite/base": "1.0.0",
    "@bob/bodies": "2.1.0",
    "@alice/winter-clothes": "1.2.0",
    "@bob/side-arts": "1.0.0",
  },
  colors: {"skin": "@charasprite/base/skin-tan"}, // colors with scope: Character
  root: (component: "@bob/bodies/body-a", slots: {
    "head": [(component: "@bob/bodies/head-a", slots: {
      "face":     [(component: "@bob/bodies/face-a")],
      "hair":     [(component: "@bob/bodies/ponytail")],
      "features": [(component: "@bob/bodies/cat-ears")],
      "headwear": [(component: "@alice/winter-clothes/cap")],
    })],
    "outfit": [
      (component: "@alice/winter-clothes/shirt"),
      (component: "@alice/winter-clothes/pants"),
      (
        component: "@alice/winter-clothes/coat",
        colors: {"main": "@alice/winter-clothes/fabric-red"},
        arts: {"@charasprite/base/humanoid-side": "@bob/side-arts/coat-side"}, // extra art to use
      ),
    ],
    "tail": [(component: "@bob/bodies/cat-tail")],
    "right_hand": [(component: "@bob/bodies/greatsword")],
    "back": [(component: "@alice/winter-clothes/backpack")],
  }),
)
```

- If a `scope: Component` color is omitted, the `base` color is kept.
- A `scope: Character` color is required if at least one component uses that group.

### Choosing the art

1. If `arts` has an entry for the view, use that extra art.
2. Otherwise, use the art in the component's `views`.
3. If there is neither, the component cannot be drawn in that view.

Components left out by the view's `omits` are skipped before this choice.

Installed extra art is never chosen automatically. This prevents the appearance from changing between environments.
An editing tool may write the entry automatically if only one extra art is available.

### Display settings

The view, pose, direction, elapsed time and light are not saved. They are passed when displaying the character.

```ron
(
  view: "@charasprite/base/humanoid-quarter",
  pose: "walk", direction: Left, time_ms: 240,
  light: (direction: (-1, -1, 2), shadow_steps: 1),
)
```

The `direction` of `light` points to where the light comes from: right, down and toward the viewer are positive, so the example is lit from the upper left. The third number must be at least 1. When `light` is omitted, there is no shading and there are no cast shadows.

## 8. Rendering steps

1. For each component, choose the art for the selected view. Within it, go through the body's `body_types` from the first and choose the matching art for each piece of clothing. For `by_head` components, choose in the same way from the head's `head_types`.
2. If the requested pose is not supported, replace it with its `fallback` pose (chapter 3). From here on, use the replacement pose and its frames.
3. Determine the states of hair, animal ears, tails and so on from the `covers` of hats and clothes. If there are several, use the outermost. Compare tiers, and within the same tier, treat the one later in tree order as further outside.
4. Choose images from the state, pose, direction and frame. If the pose is missing, use `default_pose` (within state art, the `default_pose` of that state). For `Mirror` directions, flip the images, offsets and the horizontal component of normals frame by frame.
5. Replace colors that exactly match the component's `base` colors with the colors of the same number in the selected palette. Keep the opacity, and leave colors that do not match.
6. Erase with masks.
7. Add offsets from parent to child, then stack in layer order and, within a layer, in tree order (parent, its children, next sibling). Slots are visited in name order. `Reversed` layers use the reverse order. Multiple images that one component has in the same layer are always drawn in the order written.
8. Add shading and cast shadows by shifting palette steps according to normals and elevation. For cast shadows, shift the outline of the higher component away from the light according to the difference in height, and darken the lower components it overlaps by `shadow_steps` steps. For shading, compare how directly the normal and a flat surface face the light (the cosine of the angle), and shift by twice the difference, rounded.
9. Output the ground shadow as a separate image. It is an ellipse centered on `ground`, as wide as the body, and does not depend on the light. If the view has no `ground`, there is no ground shadow.

If the results up to step 7 (color numbers, normals and elevation) are passed on, steps 8 and 9 can also be done in a shader in the game.
When saving as an image, specify the light and bake it in.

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
| `replace` | Swaps in a component of the same kind. Keeps the children, and the colors whose name and group both match |
| `set_color` / `reset_color` | Changes or resets the color of a component |
| `set_shared_color` | Changes a color shared by the whole character, such as skin |
| `set_art` / `reset_art` | Selects or resets the extra art used for each view |
| `check_view` | Returns the components that cannot be drawn in the view, with the reasons. Also returns the poses that will be drawn in a replacement pose, and the components that cause it, and the components left out by `omits` |

- When an operation fails, nothing changes.
- Operations check only the rules of the rig. They do not fail because art is missing or types do not match.
- There are three reasons a component cannot be drawn: "no art for the view", "body type does not match" and "head type does not match". If there is even one, that view is not drawn. Being drawn in a replacement pose is not one of these reasons.
- `replace` does not keep the `arts` entries.

## 10. Validation

| Target | What to check |
|---|---|
| Package | The ID, `format`, `license` and `credits` are valid |
| | Dependencies are present, their versions are sufficient, and they are not circular |
| | It references only data in itself and in the packages listed directly in `requires` |
| | The `id` in `package.ron` matches the folder path under `packages/` |
| | Except in `package.ron`, `id` contains only a name and matches the file name |
| File | Paths do not leave the package (`..`, absolute paths, links) |
| | Image sizes, the number of files and the tree depth are within limits |
| Update | Compared with the published version, changes to rigs and views are compatible. Checked by a tool before publishing, not when loading |
| Rig | Everything referred to by name exists |
| | Required slots are not circular |
| | `default_pose` has no `fallback`, and `fallback` is not circular |
| | No kind specifies both `by_body` and `by_head` |
| | Without `head`, there are no `by_head` kinds |
| | With `head`, `by_head` kinds can be placed only under the kind given in `head` |
| View | The rig exists, `poses` has every pose without `fallback`, and it has no pose that is not in the rig |
| | With `default_pose_only`, `poses` has only `default_pose` |
| | The kinds in `omits` exist in the rig, are not duplicated, and are neither the `root` nor the `head` kind |
| | The size and position of each area in `crops` are within limits, and `Neck` is used only with `neck` |
| | The kinds and slots in `anchors` exist in the rig |
| | `neck` is present if the rig has `head`, and absent otherwise |
| | The directions are allowed by the style, and each `Mirror` refers to a direction with `Layers` |
| | All `Layers` have the same set of names, and `elevation` never decreases from back to front |
| | `frames` is at least 1, and if it is 2 or more, `frame_ms` is also at least 1 |
| | `default_pose` has one frame, and `anchors`, `ground` and `neck` (if present) are inside the canvas. Without `ground`, no pose overrides it |
| Head type | The rig has `head` |
| Palette | The number of colors matches the `size` of the group. Warn if they are not in order from dark to light |
| Component | It has the fields that match the settings of its kind |
| | The `root` kind has at least one entry in `body_types` and the `head` kind at least one in `head_types`, all belonging to the same rig |
| | The tier and regions are within the `tiers` and `wearable` of the kind |
| | The groups of `base` match, and no color is duplicated among the `base` palettes of a component |
| Art (`views`, extra art) | The view and the component belong to the same rig |
| | The view does not have the kind in `omits` |
| | The layers exist in the view, and the form matches the `by_body` and `by_head` of the kind |
| | `types` is not empty, and no type is duplicated within one art definition |
| | Required poses, directions and frame counts are complete, and there is no pose that is not in the view |
| | In `by_pose` components, each pose with `fallback` that is written is present in all `parts` and in all slots of `offsets` |
| | The `target` and `state` in `covers` exist in the rig |
| Character | The kinds and counts in slots, and the colors, are valid |
| | No "tier × region" is duplicated under the same parent, and each slot is in tier order |
| | The extra art in `arts` is for that component and that view |
| Rendering | Every component has art for the selected view, and the body and head types match |
| Image | The size of `normal` matches the original image |
| | The sheet holds enough frames for `row` and the frame count |
| | `at` and the output area are within limits |
| | If there are `templates`, the outlines of bodies and heads match them |
| | Warn if a mask has translucent pixels. Warn if a `base` color is not used |

## 11. Credits output

A list of authors, licenses and sources is made from the components, extra art, body types, head types and palettes used in a character.
When exporting images, only the art used in that view is included.
When exporting PNG files, `credits.txt` is written to the same place.

## 12. What to settle before publishing

Compatible additions are possible after publishing, but removals, renames and changes of meaning are not (chapter 3). Settle the following first.

| Data | What to settle |
|---|---|
| Rig | `root`, `head`, `One` slots, poses without `fallback`, the order of tiers, the `by_*` settings, and the number of colors in color groups |
| View | Directions other than `Mirror`, the order of existing layers, `canvas`, `ground`, `neck`, the positions of `anchors`, frame counts, `omits`, and `default_pose_only` |

Kinds, slots, tiers, regions, states, color groups and poses with `fallback` can be added later, so add them when they are needed.
A rig affects every view, so decide it with particular care.
Views, body types, head types, palettes, components and extra art can be added later by anyone.

## 13. Out of scope

- Shadows cast within a single piece of art, and hair deformed by hats
- Events such as hit detection and footsteps
- Determining whether a combination of licenses is lawful, and verifying the identity behind namespaces

Colors not managed by a palette receive neither shading nor shadows.

## 14. Implementation order

1. IDs, rigs, views, slots, directions, layers, image placement, layered clothing, regions
2. Poses and fallback, offsets, body types, head types, palettes
3. Masks, states, frames
4. Package loading, version and compatibility checks, extra art, credits output
5. Elevation, ground shadow, normals
