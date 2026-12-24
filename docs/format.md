# charasprite データフォーマット仕様(案)

部品を組み合わせてキャラクターを表現する、スプライトのデータフォーマット。
ファイル形式は RON。例の `/* */` は、同じ形の繰り返しを省略した箇所を表す。

## 1. 構成

| データ | 役割 |
|---|---|
| パッケージ | 配布の単位。作者、ライセンス、依存関係 |
| スキーマ | 共通規格。スタイル、向き、ポーズ、部位の種類、親子のルール |
| 体型 | 身体と服が守る輪郭の約束 |
| 頭の型 | 頭と、顔・髪・帽子・獣耳などが守る輪郭の約束 |
| パレット | 差し替え用の色 |
| コンポーネント | 身体、髪、服などの素材 |
| キャラクター | コンポーネントを組み合わせた木 |

コンポーネントは1つのスキーマに属し、スキーマはスタイルを1つ持つ。
スキーマが違うデータの間に互換性はない。したがって、スタイルが違う素材は混ざらない。

### IDの決まり

- 形は `作者/名前`。使えるのは英小文字、数字、`-`、`_`。
- 同じパッケージ内の参照でも、省略せずに書く。
- 公開したIDの意味は変えない。互換性が切れる変更は新しいIDにする。
- スキーマ内の名前(`body`、`walk` など)には作者名を付けない。

## 2. パッケージ

```
winter-clothes/
├─ package.ron
├─ schemas/      *.ron
├─ body_types/   *.ron
├─ head_types/   *.ron
├─ palettes/     *.ron
├─ components/   *.ron
└─ images/       *.png
```

不要なフォルダは省略できる。画像のパスはパッケージのルートから書く。

```ron
// package.ron
(
  format: 1, // データ形式の版
  id: "alice/winter-clothes",
  version: "1.2.0",
  license: "CC-BY-4.0",
  credits: [(name: "Alice", url: "https://example.com")],
  requires: {"charasprite/base": "1.0.0", "bob/bodies": "2.1.0"}, // 必要な最低の版
)
```

パッケージが定義できるのは、自分の作者名のIDだけとする。

### 読み込みの手順

1. すべての `package.ron` を読み、`requires` の順に並べる。
2. スキーマ、体型、頭の型、パレット、コンポーネントの順に検証して登録する。
3. 問題のあるパッケージと、それに依存するパッケージだけを除外し、理由を一覧で示す。
4. キャラクターを組み立てる。足りない素材は、必要なパッケージ名とともにまとめて報告する。

## 3. スキーマ

```ron
(
  id: "charasprite/humanoid-quarter",
  style: QuarterView, // QuarterView | Isometric | TopDown | SideView
  canvas: (64, 64), // 位置の基準になる範囲。絵ははみ出してもよい
  ground: (32, 60), // 足元の中心
  neck: (32, 24),   // 首の付け根。すべての頭をこの位置に合わせて描く
  directions: {
    Down: Layers([ // 先頭が最も奥
      (name: "held_back",     elevation: 0), // 手に持つ物
      (name: "hair_outer",    elevation: 0),
      (name: "hat_back",      elevation: 0),
      (name: "feature_back",  elevation: 0), // 獣耳や角
      (name: "hair_back",     elevation: 0),
      (name: "wings_back",    elevation: 0),
      (name: "tail_back",     elevation: 0),
      (name: "carry_back",    elevation: 0), // 背負う物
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
    Right: Layers([ /* Down と同じ */ ]),
    Left: Mirror(Right), // Right を左右反転
  },
  poses: { // ground と directions をポーズごとに上書きできる
    "stand": (), // 省略時は frames: 1
    "sit":   (ground: (32, 56)),
    "walk":  (frames: 4, frame_ms: 120, playback: Loop), // Loop | Once
  },
  default_pose: "stand",
  color_groups: {
    "skin":   (size: 4, scope: Character),
    "hair":   (size: 4, scope: Component), // 獣耳や尻尾の毛にも使う
    "horn":   (size: 4, scope: Component),
    "scale":  (size: 4, scope: Component), // 鱗
    "wing":   (size: 4, scope: Component), // 羽毛や翼膜
    "fabric": (size: 4, scope: Component), // 革にも使う
    "metal":  (size: 4, scope: Component),
    "wood":   (size: 4, scope: Component),
  },
  wear: (
    tiers: ["underwear", "inner", "middle", "outer"], // 先頭が最も内側
    regions: [
      "head", "neck", "torso", "arms", "hands", "legs", "feet",
      "grip_right", "grip_left", // 手の中。手袋は hands
    ],
  ),
  root: "body",
  head: "head", // 頭の型を決める種類
  kinds: {
    "body": (by_pose: true, slots: {
      "head":   (accepts: ["head"], count: One),
      "outfit": (accepts: ["clothes"], count: Many), // 先頭が最も内側
      "tail":   (accepts: ["tail"], count: Optional, anchor: (32, 42)),
      "wings":  (accepts: ["wings"], count: Optional, anchor: (32, 32)),
      "right_hand": (accepts: ["held_right"], count: Optional, anchor: (24, 42)),
      "left_hand":  (accepts: ["held_left"], count: Optional, anchor: (40, 42)),
      "back":       (accepts: ["carried"], count: Many, anchor: (32, 32)),
    }),
    "head": (slots: {
      "face":     (accepts: ["face"], count: One),
      "hair":     (accepts: ["hair"], count: Optional),
      "features": (accepts: ["head_feature"], count: Many), // 獣耳や角
      "headwear": (accepts: ["headwear"], count: Many),
    }),
    "clothes": (
      by_pose: true, by_body: true,
      wearable: ["neck", "torso", "arms", "hands", "legs", "feet"], // head は占有できない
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

### 親子関係

親が、受け入れる種類と個数をスロットで宣言する。スロットのない組み合わせは作れない。

| 個数 | 意味 |
|---|---|
| `One` | 必ず1つ |
| `Optional` | 0または1つ |
| `Many` | 0個以上。順序を持つ |

スロットの `anchor` は、子の付け根を合わせる位置を表す。省略できる。
子は付け根を `anchor` に合わせて描き、親はそこからのずれを `offsets` に書く。

### 種類の設定

| 設定 | 意味 |
|---|---|
| `by_pose` | 全ポーズの絵が必須。なければ `default_pose` だけが必須 |
| `by_body` | 体型ごとの絵を持つ |
| `by_head` | 頭の型ごとの絵を持つ |
| `wearable` | 段と占有部位を持つ。値は、占有してよい部位の一覧 |
| `tiers` | 使ってよい段の一覧。省略時はすべての段 |
| `states` | 帽子や服などの影響で切り替わる状態 |

### 向きとレイヤー

- 向きは `Down`、`Up`、`Left`、`Right` と斜め4つから選ぶ。`SideView` で使えるのは `Left` と `Right` だけ。
- レイヤー名は画面上の前後ではなく、身体から見た位置を表す。`clothes_back` は常に服の背中側を指す。
- `order` の省略時は `Normal`。`Reversed` では、そのレイヤー内の描画順を丸ごと逆にする。
- `elevation` は手前への高さ(ピクセル)で、落ち影の計算に使う。

### 頭と身体

- `head` は頭の輪郭を描き、`face` は目や口などだけを描く。
- 頭は、首の付け根を `neck` に合わせて描く。身体は、自分の首が `neck` からどれだけずれているかを `offsets` の `"head"` に書く。
- 首は身体側に描き、その上に頭を重ねる。
- 頭と身体の間に、型の互換性チェックはない。どの頭も、すべての身体に付けられる。
- 頭身のバランスは検証しない。
- `offsets` は位置だけを動かす。寝るなど頭の角度が変わるポーズでは、`head` とその子にもそのポーズの絵を用意する。

### 獣耳と角

- 獣耳や角は `head_feature` とし、頭の `features` に付ける。左右の一組を1つの部品として描く。
- `feature_front` は前髪より手前、`feature_back` は後ろ髪より後頭部側の外にある。どちらも帽子の下になる。
- 根元を髪で隠したいときは、隠れる部分を描かずに表現する。
- 獣耳と角は同時に付けられる。占有部位を持たないので、重なりは検証しない。
- 人の耳は `head` に描く。獣耳を付けても自動では消えないので、不要なら耳のない頭を使う。

### 尻尾と翼

- 尻尾は `tail`、翼は `wings` とし、身体の同名のスロットに付ける。付け根が違うので、スロットを分ける。
- 左右の翼や、複数本の尻尾は、1つの部品として描く。
- 普段は `tail_back`、`wings_back` に描く。身体の前に回した尻尾は `tail_front`、横向きで手前に来る翼は `wings_front` に描く。
- 背面のレイヤーは服の外側にあるので、後ろ姿では服の上に見える。服に穴を開ける必要はない。
- 体型ごとの絵は持たない。体型による付け根の違いは、身体の `offsets` で合わせる。
- 必須の絵は `default_pose` だけ。他のポーズでは付け根だけが動く。揺らしたいポーズや、形が変わる `sit` などには絵を用意する。
- 占有部位を持たないので、服との重なりは検証しない。

### 手に持つ物

- 右手の物は `held_right`、左手の物は `held_left` とする。左右はキャラクター自身から見た側を指す。
- 片手の物は、自分の側の `grip_*` だけを占有する。両手で持つ物は `held_right` とし、`grip_right` と `grip_left` を占有する。これで、両手剣と盾は同時に持てない。
- 左右では重なり方が違うので、同じ剣でも右手用と左手用を別の部品にする。
- 身体より手前に来る絵は `held_front`、奥に来る絵は `held_back` に描く。横向きでは手前の手が `held_front` になる。
- 握った指に隠れる部分は描かない。
- 手の動きには、身体の `offsets` で付いていく。両手で持つ物は右手に付いていく。
- `Mirror` の向きでは左右が反転し、武器を持つ手も逆に見える。これを避けるスキーマでは、`Mirror` を使わず `Layers` で書く。

### 背負う物

- 鞄、矢筒、背中に掛けた剣や盾は `carried` とし、身体の `back` に付ける。
- 本体は `carry_back`、肩紐は `carry_front` に描く。どちらも服の外側になる。
- 体型ごとの絵は持たない。紐を体型に沿わせたい鞄や、腰に付ける物は、`regions` が空の `clothes` として作る。
- 手に持った剣と背中に掛けた剣は別の部品とし、付け替えて表現する。
- 翼や尻尾との重なりは検証しない。

### 重ね着と占有

- 同じ親が持つ全スロットを通して、同じ段の同じ部位を2つの部品が占有することはできない。
- 1つのスロットの中は、内側の段から外側の段の順に並べる。同じ段の中では順番を自由に決められる。
- `regions` が空の部品は、他とぶつからない。
- 服は首までとし、頭を覆うものは `headwear` にする。下ろしたフードは服の一部として描き、かぶったフードは別の `headwear` にする。

## 4. 体型、頭の型、パレット

```ron
// 体型
(
  id: "charasprite/slim",
  schema: "charasprite/humanoid-quarter",
  template: { /* ポーズ → 向き → 基準の輪郭。任意 */ },
)
```

体型を分けるのは、服を描き直す必要がある違いだけとする。
作者名は身体の作者ではなく、その体型の規格を決めた人を表す。

```ron
// 頭の型
(
  id: "charasprite/round",
  schema: "charasprite/humanoid-quarter",
  template: { /* 体型と同じ形。任意 */ },
)
```

頭の型を分けるのは、顔、髪、帽子、獣耳などを描き直す必要がある違いだけとする。

```ron
// パレット
(
  id: "alice/fabric-red",
  schema: "charasprite/humanoid-quarter",
  group: "fabric",
  colors: ["#4A1B22", "#7C2F3A", "#B34F5C", "#E08F9A"], // 必ず暗い順
)
```

## 5. コンポーネント

### 身体

```ron
(
  id: "bob/body-a", schema: "charasprite/humanoid-quarter", kind: "body",
  body_types: ["bob/slim", "charasprite/slim"], // 満たす体型。優先順
  colors: {"skin": (group: "skin", base: "charasprite/skin-light")},
  art: Common((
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
    offsets: { // 子を何ピクセル動かすか
      "head": { // neck からのずれ。頭の子も一緒に動く
        "stand": {Down: Fixed(0, 0), Up: Fixed(0, 0), Right: Fixed(0, 0)},
        "sit":   {Down: Fixed(0, 10), Up: Fixed(0, 10), Right: Fixed(0, 10)},
        "walk":  {Down: Frames([(0, 0), (0, -1), (0, 0), (0, -1)]), /* Up、Right */},
      },
      "tail": { // スロットの anchor からのずれ
        "stand": {Down: Fixed(0, 0), Up: Fixed(0, 0), Right: Fixed(-4, 0)},
        /* 他のポーズ */
      },
      "right_hand": {
        "walk": {Down: Frames([(0, 0), (0, -2), (0, 0), (0, 1)]), /* Up、Right */},
        /* 他のポーズ */
      },
      /* "wings"、"left_hand"、"back" も同じ形。"outfit" はずれなしなので省略 */
    },
  )),
)
```

`body_types` は、`root` に指定した種類だけが持つ。

### 頭

```ron
(
  id: "bob/head-a", schema: "charasprite/humanoid-quarter", kind: "head",
  head_types: ["charasprite/round"], // 満たす頭の型。優先順
  colors: {"skin": (group: "skin", base: "charasprite/skin-light")},
  art: Common((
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
)
```

`head_types` は、`head` に指定した種類だけが持つ。

### 服

```ron
(
  id: "alice/coat", schema: "charasprite/humanoid-quarter", kind: "clothes",
  wear: (tier: "outer", regions: ["torso", "arms", "legs"]),
  colors: {"main": (group: "fabric", base: "charasprite/fabric-blue")},
  art: ByBody([
    (
      types: ["charasprite/slim", "bob/slim"], // この絵を使う体型
      parts: [
        (layer: "clothes_back", images: { /* 全ポーズ */ }),
        (layer: "clothes_front",
         elevation: 4, // 任意。内側の服に影を落とす
         images: {
           "stand": {
             Down: Image(path: "images/coat.png", at: (20, 28), normal: "images/coat_n.png"), // normal は任意
             /* Up、Right */
           },
           /* 他のポーズ */
         }),
      ],
    ),
  ]),
  // 任意。license は上書き、credits はパッケージの分に追加
  credits: [(name: "Carol", url: "https://example.org", note: "原画")],
)
```

服は、全体型に対応しなくてもよい。

### 髪

```ron
(
  id: "bob/ponytail", schema: "charasprite/humanoid-quarter", kind: "hair",
  colors: {"main": (group: "hair", base: "charasprite/hair-brown")},
  art: ByHead([
    (
      types: ["charasprite/round"],
      parts: [ /* 通常の絵 */ ],
      states: { // 任意。parts を丸ごと置き換える
        "pressed": (parts: [
          (layer: "hair_front", images: { /* 押さえられた前髪 */ }),
          (layer: "hair_outer", images: { /* 帽子から出た髪 */ }),
        ]),
      },
    ),
  ]),
)
```

顔も同じく `ByHead` で書く。`by_head` の部品は、全部の頭の型に対応しなくてもよい。

### 獣耳と角

```ron
(
  id: "bob/cat-ears", schema: "charasprite/humanoid-quarter", kind: "head_feature",
  colors: {"fur": (group: "hair", base: "charasprite/hair-brown")},
  art: ByHead([
    (
      types: ["charasprite/round"],
      parts: [
        (layer: "feature_front", images: { /* 前から見える耳 */ }),
        (layer: "feature_back",  images: { /* 後ろから見える耳 */ }),
      ],
      states: { // 任意
        "pressed": (parts: [ /* 帽子の下で寝かせた耳 */ ]),
      },
    ),
  ]),
)
```

毛の色は髪と自動では連動しない。揃えるときは、両方に同じパレットを指定する。
同じ向きで両方のレイヤーに描く必要がなければ、片方を `Hidden` にする。

### 尻尾と翼

```ron
(
  id: "bob/cat-tail", schema: "charasprite/humanoid-quarter", kind: "tail",
  colors: {"fur": (group: "hair", base: "charasprite/hair-brown")},
  art: Common((
    parts: [
      (layer: "tail_back", images: {
        "stand": { /* 全方向 */ },
        "walk":  { /* 任意。揺れる尻尾 */ },
      }),
    ],
    states: { // 任意
      "tucked": (parts: [ /* 服の裾から出た先だけ */ ]),
    },
  )),
)
```

翼も `kind: "wings"` として同じ形で書く。
尻尾や翼を隠す服は、帽子と同じく `covers` で指定する。長いコートなら次のように書く。

```ron
covers: [
  (target: "tail", state: "tucked", mask: Fallback(Full)),
  (target: "wings", mask: Always(Full)),
]
```

### 武器、盾、鞄

```ron
(
  id: "bob/greatsword", schema: "charasprite/humanoid-quarter", kind: "held_right",
  wear: (tier: "outer", regions: ["grip_right", "grip_left"]), // 両手で持つ
  colors: {
    "blade": (group: "metal", base: "charasprite/metal-steel"),
    "grip":  (group: "wood", base: "charasprite/wood-oak"),
  },
  art: Common((
    parts: [
      (layer: "held_front", images: {
        "stand": {
          Down: Image(path: "images/greatsword.png", at: (18, -12)), // 上にはみ出す
          /* Up、Right */
        },
      }),
    ],
  )),
)
```

盾は `kind: "held_left"`、`regions: ["grip_left"]` とする。鞄は `kind: "carried"` とし、`wear` を書かない。

### 帽子

```ron
(
  id: "alice/cap", schema: "charasprite/humanoid-quarter", kind: "headwear",
  wear: (tier: "outer", regions: ["head"]),
  art: ByHead([
    (
      types: ["charasprite/round"],
      parts: [ /* hat_front、hat_back の絵 */ ],
      covers: [
        (target: "hair", state: "pressed",
         mask: Fallback(Images({ /* 不透明な部分を消す */ }))),
        (target: "head_feature", state: "pressed",
         mask: Fallback(Images({ /* 帽子に収まる部分を消す */ }))),
      ],
    ),
  ]),
)
```

`head_feature` を `covers` に書かなければ、獣耳や角は帽子からはみ出た部分だけが見える。
すべて隠すフードでは、`mask: Always(Full)` を指定する。

### `art` の書き方

| 書き方 | 使う種類 |
|---|---|
| `Common(...)` | `by_body` も `by_head` もない種類 |
| `ByBody([(types: [体型], ...)])` | `by_body: true` |
| `ByHead([(types: [頭の型], ...)])` | `by_head: true` |

`by_body` と `by_head` は同時に指定できない。
同じ絵で済む型は `types` にまとめる。1つの部品の中で、同じ型を複数の絵に書くことはできない。

### 画像

| 指定 | 意味 |
|---|---|
| `Image(path, at, normal)` | 1枚絵。複数フレームのポーズでは、全フレームで同じ絵 |
| `Sheet(path, row, frame, at, normal)` | 同じ大きさのコマが横に並ぶシートの `row` 行目。`frame` はコマの大きさで、省略時はキャンバスと同じ |
| `Hidden` | 描かない。マスクでは「消さない」 |

- `normal`(法線マップ)は任意。省略時は平らな面として扱う。
- 画像の大きさは自由。`at` は画像(シートではコマ)の左上を置くキャンバス上の位置で、省略時は `(0, 0)`。負の値や、キャンバスからはみ出す位置も使える。
- `at` は、ずれ量を足す前の位置とする。全フレームで共通なので、コマごとの動きは絵か親の `offsets` で表す。
- `Mirror` の向きでは、キャンバスの中心線で左右を反転する。幅 `w` の画像の左端は、`キャンバスの幅 - at.x - w` になる。
- マスクの画像も同じ書き方をし、持ち主と同じだけずらす。画像の外側は消さない。
- 光の当たっていない状態で描く。影は描き込まない。
- 書いたポーズには、`Mirror` 以外の全方向が必要。`Mirror` の向きは任意で上書きできる。
- `offsets` はスロットごと省略すると、ずれなしになる。

### マスクと状態

| `mask` | 動き |
|---|---|
| `Fallback(...)` | 対象に `state` の絵がないときだけ消す |
| `Always(...)` | 常に消す |

- 形は `Images`(不透明な部分を消す)か `Full`(丸ごと消す)。
- `state` は省略できる。省略したら `Always` にする。
- 対象は `target` の種類の部品と、その子。自分自身と自分の子は消さない。
- 着るもの同士では、自分より内側だけが対象。段が低いものと、同じスロットの同じ段で先に着たものを内側とする。

## 6. キャラクター

```ron
(
  format: 1,
  schema: "charasprite/humanoid-quarter",
  packages: { // 保存時に自動で記録
    "charasprite/base": "1.0.0",
    "bob/bodies": "2.1.0",
    "alice/winter-clothes": "1.2.0",
  },
  colors: {"skin": "charasprite/skin-tan"}, // scope: Character の色
  root: (component: "bob/body-a", slots: {
    "head": [(component: "bob/head-a", slots: {
      "face":     [(component: "bob/face-a")],
      "hair":     [(component: "bob/ponytail")],
      "features": [(component: "bob/cat-ears")],
      "headwear": [(component: "alice/cap")],
    })],
    "outfit": [
      (component: "alice/shirt"),
      (component: "alice/pants"),
      (component: "alice/coat", colors: {"main": "alice/fabric-red"}),
    ],
    "tail": [(component: "bob/cat-tail")],
    "right_hand": [(component: "bob/greatsword")],
    "back": [(component: "alice/backpack")],
  }),
)
```

- `scope: Component` の色を省略すると、`base` の色のままになる。
- `scope: Character` の色は、そのグループを使う部品が1つでもあれば必須。

ポーズ、向き、経過時間、光は保存せず、表示するときに渡す。

```ron
(
  pose: "walk", direction: Left, time_ms: 240,
  light: (direction: (-1, -1, 2), shadow_steps: 1),
)
```

## 7. 描画の手順

1. 身体の `body_types` を先頭から見て、服ごとに対応する絵を選ぶ。`by_head` の部品は、頭の `head_types` から同じように選ぶ。
2. 帽子や服の `covers` から、髪、獣耳、尻尾などの状態を決める。指定が複数あれば一番外側を使う。段を比べ、同じ段なら木をたどる順で後のものを外側とする。
3. 状態、ポーズ、向き、フレームから画像を選ぶ。ポーズがなければ `default_pose` を使う(状態の絵の中では、その状態の `default_pose`)。`Mirror` の向きは、画像、ずれ量、法線の左右をコマごとに反転する。
4. 部品の `base` の色と完全に一致する色を、選んだパレットの同じ番号の色に替える。透明度は保ち、一致しない色は残す。
5. マスクで消す。
6. 親から子へずれ量を足し、レイヤー順、次に木をたどる順(親、その子、次の兄弟)で重ねる。スロットは名前順にたどる。`Reversed` のレイヤーは逆順。同じ部品が同じレイヤーに持つ複数の画像は、常に書いた順に描く。
7. 法線と高さから、パレットの段をずらして陰影と落ち影を付ける。落ち影は、高い部品の輪郭を高さの差に応じて光と反対側へずらし、重なった低い部品を `shadow_steps` 段暗くする。
8. `ground` を基準に、接地影を別の画像として出力する。

6までの結果(色番号、法線、高さ)を渡せば、7と8はゲーム側のシェーダーでも処理できる。
画像として保存するときは、光を指定して焼き込む。

### 出力の範囲

- キャンバスの外に出た部分も切り取らない。
- 出力の大きさは、キャンバスと、書き出す全ポーズ、向き、フレームの絵、接地影をすべて含む最小の長方形とする。コマごとに大きさは変えない。
- 画像と一緒に、その中での `ground` の位置を出力する。大きさが変わっても、足元を揃えて表示できる。
- 大きさを固定したいときは、範囲を指定して切り取る。

## 8. 操作

| 操作 | 動き |
|---|---|
| `attach` | 段に合う位置へ着せる(同じ段なら一番外側)。ぶつかれば失敗し、相手の一覧を返す |
| `wear` | ぶつかる服を脱がせて着せ、脱がせた服を返す |
| `detach` | 子ごと外す。必須スロットからは外せない |
| `insert` / `reorder` | 段の順を崩さない範囲で、位置を指定する |
| `replace` | 同じ種類に差し替える。子と、名前もグループも同じ色を引き継ぐ |
| `set_color` / `reset_color` | 部品の色を替える、戻す |
| `set_shared_color` | 肌など、全体の色を替える |

失敗したときは何も変えない。
身体の差し替えで体型が合わない服や、頭の差し替えで頭の型が合わない部品があれば、その一覧を返す。

## 9. 検証

| 対象 | 確認すること |
|---|---|
| パッケージ | ID、`format`、`license`、`credits` が正しい |
| | 依存がそろい、版が足り、循環していない |
| | 定義は自分の作者名だけ、参照は `requires` の範囲だけ |
| | 同じ種類のデータでIDが重複しない。重複したらどちらも使わない |
| ファイル | パスがパッケージの外に出ない(`..`、絶対パス、リンク) |
| | 画像の大きさ、ファイル数、木の深さが上限内 |
| スキーマ | 名前の参照先がある |
| | 向きがスタイルで使え、`Mirror` の参照先が `Layers` である |
| | 全 `Layers` の名前の組が同じで、`elevation` が奥から手前へ減らない |
| | `frames` が1以上で、2以上なら `frame_ms` も1以上 |
| | `default_pose` が1フレームで、`ground`、`neck`、`anchor` がキャンバス内にある |
| | 必須スロットが循環しない |
| | `by_body` と `by_head` を同時に指定した種類がない |
| | `by_head` の種類は、`head` に指定した種類の下にしか置けない |
| パレット | 色数がグループの `size` と一致する。暗い順でなければ警告 |
| コンポーネント | 種類の設定に合う項目を持つ |
| | `body_types`、`head_types` が1つ以上あり、同じスキーマに属する |
| | 段と占有部位が、種類の `tiers` と `wearable` の範囲にある |
| | `types` が空でなく、部品の中で型が重複しない |
| | 必須のポーズ、向き、フレーム数がそろう |
| | `base` のグループが合い、部品内の `base` に同じ色が重複しない |
| | `covers` の `target` と `state` が存在する |
| キャラクター | スロットの種類と個数、体型、頭の型、色が合う |
| | 同じ親の中で「段 × 部位」が重複せず、スロット内が段の順に並ぶ |
| 画像 | `normal` の大きさが元の絵と一致する |
| | シートに、`row` とフレーム数の分のコマが収まる |
| | `at` と出力の範囲が上限内 |
| | `template` があれば、身体や頭の輪郭と一致する |
| | マスクに半透明があれば警告。`base` の色が使われていなければ警告 |

## 10. クレジットの出力

キャラクターで使った部品、体型、頭の型、パレットから、作者、ライセンス、出典の一覧を作る。
PNG を書き出すときは、同じ場所に `credits.txt` を出力する。

## 11. 公開前に確定させるもの

スキーマは公開後に変えられないため、次の一覧は最初に固める。

- 向き、ポーズ、レイヤー
- 種類、スロット、状態、首と `anchor` の位置
- 段、占有部位、色のグループ

体型、頭の型、パレット、コンポーネントは、後から誰でも追加できる。

## 12. 扱わないもの

- 1枚の絵の中で落ちる影、帽子による髪の変形
- 当たり判定や足音などのイベント
- ライセンスの組み合わせが適法かの判定、作者名の本人確認

パレットで管理していない色には、陰影も影も付かない。

## 13. 実装の順番

1. ID、スキーマ、スロット、向き、レイヤー、画像の配置、重ね着、占有
2. ポーズ、ずれ量、体型、頭の型、パレット
3. マスク、状態、フレーム
4. パッケージの読み込み、クレジット出力
5. 高さ、接地影、法線
