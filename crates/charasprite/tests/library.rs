mod common;

use std::fs;

use charasprite::{Library, PackageData, compat};
use common::*;

const RIG: &str = "@charasprite/base/rigs/humanoid.ron";
const QUARTER: &str = "@charasprite/base/views/humanoid-quarter.ron";
const BODY: &str = "@example/starter/components/body-a.ron";
const SHIRT: &str = "@example/starter/components/shirt.ron";
const HAIR: &str = "@example/starter/components/short-hair.ron";
const COAT: &str = "@example/winter/components/coat.ron";
const CAP: &str = "@example/winter/components/cap.ron";

#[test]
fn examples_have_no_problems() {
    let library = Library::load(examples().join("packages")).unwrap();
    assert!(library.excluded().is_empty(), "{:#?}", library.excluded());
    assert!(library.warnings().is_empty(), "{:#?}", library.warnings());
    assert_eq!(library.packages().len(), 3);
}

/// 1か所書き換えると、そのパッケージが、期待した理由で除外される。
#[test]
fn broken_data_is_excluded_with_a_reason() {
    #[rustfmt::skip]
    let cases = [
        // パッケージ
        ("@example/winter/package.ron", "@example/winter", "@example/other", "フォルダと違います"),
        ("@example/winter/package.ron", "format: 1", "format: 2", "版 2"),
        ("@example/winter/package.ron", "\"CC0-1.0\"", "\"\"", "license"),
        ("@example/winter/package.ron", "[(name: \"charasprite\")]", "[]", "credits"),
        ("@example/winter/package.ron", "{\"@charasprite/base\": \"0.1.0\"}", "{\"@charasprite/base\": \"0.2.0\"}", "0.2.0 が必要"),
        ("@example/winter/package.ron", "{\"@charasprite/base\": \"0.1.0\"}", "{}", "`requires` に"),
        (COAT, "id: \"coat\"", "id: \"cloak\"", "ファイル名と違います"),
        (COAT, "kind:", "kin:", "coat.ron"),
        // 骨組み
        (RIG, "default_pose: \"stand\"", "default_pose: \"fly\"", "default_pose"),
        (RIG, "{\"stand\": (), \"sit\": ()", "{\"stand\": (fallback: \"sit\"), \"sit\": ()", "`fallback` を書けません"),
        (RIG, "\"walk\": ()", "\"walk\": (), \"a\": (fallback: \"b\"), \"b\": (fallback: \"a\")", "循環"),
        (RIG, "\"wings\": (states", "\"wings\": (by_head: true, states", "頭の外"),
        (RIG, "\"face\": (by_head: true)", "\"face\": (by_head: true, by_body: true)", "同時に"),
        (RIG, "\"accessory\": ()", "\"accessory\": (slots: {\"x\": (accepts: [\"accessory\"], count: One)})", "必須スロット"),
        // ビュー
        (QUARTER, "neck: (32, 24),", "", "neck"),
        (QUARTER, "ground: (32, 60)", "ground: (32, 64)", "キャンバスの外"),
        (QUARTER, "Left: Mirror(Right)", "Left: Mirror(Left)", "Mirror"),
        (QUARTER, "(name: \"body\",          elevation: 2)", "(name: \"body\", elevation: 9)", "減っています"),
        (QUARTER, "style: QuarterView", "style: SideView", "SideView"),
        (QUARTER, "\"stand\": ()", "\"stand\": (frames: 2, frame_ms: 100)", "1フレーム"),
        (QUARTER, "frame_ms: 120", "frame_ms: 0", "frame_ms"),
        (QUARTER, "\"sit\":   (ground: (32, 56)),", "", "ポーズ `sit` がありません"),
        (QUARTER, "ground: (32, 60),", "", "ポーズにも `ground`"),
        (QUARTER, "neck: (32, 24),", "neck: (32, 24), default_pose_only: true,", "ポーズ `sit` は書けません"),
        (QUARTER, "neck: (32, 24),", "neck: (32, 24), omits: [\"gem\"],", "種類 `gem`"),
        (QUARTER, "neck: (32, 24),", "neck: (32, 24), omits: [\"head\"],", "`omits` に書けません"),
        (QUARTER, "neck: (32, 24),", "neck: (32, 24), omits: [\"tail\", \"tail\"],", "重複"),
        (QUARTER, "neck: (32, 24),", "neck: (32, 24), omits: [\"tail\"],", "種類 `tail` を描きません"),
        (QUARTER, "size: (28, 28)", "size: (0, 28)", "切り抜き `face` の大きさ"),
        (QUARTER, "at: (-14, -22)", "at: (-14, -5000)", "範囲外"),
        // パレットと部品
        ("@charasprite/base/palettes/skin-tan.ron", "\"#5A3022\", ", "", "色数"),
        (COAT, "tier: \"outer\"", "tier: \"top\"", "段 `top`"),
        (COAT, "\"arms\"", "\"head\"", "占有できません"),
        (COAT, "ByBody([", "ByHead([", "書き方"),
        (COAT, "clothes_back", "clothes_rear", "レイヤー `clothes_rear`"),
        (COAT, "@charasprite/base/slim", "@charasprite/base/wide", "ありません"),
        (COAT, "Up: Hidden,", "", "向き `Up` がありません"),
        (COAT, "\"sit\": {", "\"sleep\": {", "ポーズ `sit`"),
        (SHIRT, "row: 8", "row: 9", "コマがありません"),
        (SHIRT, "images/shirt.png", "../winter/images/coat.png", "外を指している"),
        (SHIRT, "images/shirt.png", "C:/shirt.png", "外を指している"),
        (SHIRT, "images/shirt.png", "images/none.png", "読めません"),
        (BODY, "body_types: [\"@charasprite/base/slim\"],", "", "body_types"),
        (BODY, "Frames([(0, 0), (0, -1), (0, 0), (0, -1)])", "Frames([(0, 0)])", "フレーム数と違います"),
        (HAIR, "\"pressed\":", "\"wet\":", "状態 `wet`"),
        (CAP, "target: \"hair\"", "target: \"fur\"", "種類 `fur`"),
        (CAP, "state: \"pressed\", ", "", "Always"),
    ];
    for (file, old, new, expected) in cases {
        let copy = Copy::new();
        let library = copy.edit(file, old, new).load();
        let problems: Vec<_> = library.excluded().values().flatten().collect();
        let texts: Vec<_> = problems.iter().map(|p| p.to_string()).collect();
        assert!(
            texts.iter().any(|t| t.contains(expected)),
            "{file}: {old} → {new}\n期待: {expected}\n{texts:#?}"
        );
    }
}

#[test]
fn only_dependent_packages_are_excluded() {
    let library = Copy::new().edit(COAT, "kind:", "kin:").load();
    assert_eq!(library.packages().len(), 2);
    let library = Copy::new()
        .edit(RIG, "root: \"body\"", "root: \"x\"")
        .load();
    assert!(library.packages().is_empty());
    assert_eq!(library.excluded().len(), 3);
    assert!(
        library.excluded()["@example/winter"][0]
            .message
            .contains("依存する")
    );
}

#[test]
fn circular_packages_are_excluded() {
    let copy = Copy::new();
    let requires = |other: &str| format!("requires: {{\"{other}\": \"0.1.0\", ");
    copy.edit(
        "@example/winter/package.ron",
        "requires: {",
        &requires("@example/starter"),
    );
    copy.edit(
        "@example/starter/package.ron",
        "requires: {",
        &requires("@example/winter"),
    );
    let library = copy.load();
    assert_eq!(library.packages().len(), 1);
    assert!(
        library.excluded()["@example/winter"][0]
            .message
            .contains("循環")
    );
}

#[test]
fn doubtful_data_is_only_warned_about() {
    let copy = Copy::new();
    copy.edit(
        "@charasprite/base/palettes/skin-tan.ron",
        "\"#5A3022\", \"#8F5538\"",
        "\"#8F5538\", \"#5A3022\"",
    );
    copy.edit(COAT, "fabric-blue", "fabric-cream");
    let library = copy.load();
    assert!(library.excluded().is_empty());
    let texts: Vec<_> = library.warnings().iter().map(|p| p.to_string()).collect();
    assert_eq!(texts.len(), 2, "{texts:#?}");
    assert!(texts[0].contains("暗い順"));
    assert!(texts[1].contains("使われていません"));
}

#[test]
fn outlines_are_compared_with_templates() {
    let copy = Copy::new();
    let slim = "@charasprite/base/body_types/slim.ron";
    let template = |image: &str| {
        let sheet = |row| format!("Sheet(path: \"images/{image}\", row: {row})");
        format!(
            "rig: \"@charasprite/base/humanoid\",\n templates: {{\"{VIEW}\": {{\"stand\": {{Down: {}, Up: {}, Right: {}}}}}}},",
            sheet(0),
            sheet(1),
            sheet(2),
        )
    };
    let images = copy.path("@charasprite/base/images");
    fs::create_dir_all(&images).unwrap();
    for name in ["body.png", "shirt.png"] {
        let from = copy.path("@example/starter/images").join(name);
        fs::copy(from, images.join(name)).unwrap();
    }
    copy.edit(
        slim,
        "rig: \"@charasprite/base/humanoid\",",
        &template("body.png"),
    );
    let library = copy.load();
    assert!(library.excluded().is_empty(), "{:#?}", library.excluded());
    copy.edit(slim, "body.png", "shirt.png");
    let library = copy.load();
    assert!(
        library.excluded()["@example/starter"][0]
            .message
            .contains("見本と違います")
    );
}

#[test]
fn additions_are_compatible_and_other_changes_are_not() {
    let check = |edits: &[(&str, &str, &str)]| {
        let copy = Copy::new();
        copy.edit("@charasprite/base/package.ron", "\"0.1.0\"", "\"0.1.1\"");
        for (file, old, new) in edits {
            copy.edit(file, old, new);
        }
        let read = |dir: std::path::PathBuf| PackageData::read(&dir).unwrap();
        compat::package(
            &read(examples().join("packages/@charasprite/base")),
            &read(copy.path("@charasprite/base")),
        )
    };
    #[rustfmt::skip]
    let compatible = [
        (RIG, "\"walk\": ()", "\"walk\": (), \"attack\": (fallback: \"stand\")"),
        (RIG, "\"accessory\": ()", "\"accessory\": (), \"halo\": ()"),
        (RIG, "\"inner\", \"middle\"", "\"inner\", \"armor\", \"middle\""),
        (RIG, "accepts: [\"carried\"]", "accepts: [\"carried\", \"accessory\"]"),
        (RIG, "states: [\"tucked\"]", "states: [\"tucked\", \"raised\"]"),
        (QUARTER, "\"back\":  (32, 32),", "\"back\": (32, 32), \"outfit\": (32, 32),"),
        (QUARTER, "Left: Mirror(Right)", "Left: Mirror(Right), DownLeft: Mirror(Down)"),
        (QUARTER, "crops: {", "crops: { \"bust\": (at: (0, 0), size: (64, 40)),"),
        (QUARTER, "(name: \"face\",          elevation: 4)", "(name: \"glow\", elevation: 4), (name: \"face\", elevation: 4)"),
    ];
    for edit in compatible {
        assert_eq!(check(&[edit]), Vec::<String>::new(), "{edit:?}");
    }
    #[rustfmt::skip]
    let breaking = [
        (RIG, "\"walk\": ()", "\"walk\": (), \"attack\": ()"),
        (RIG, "\"sit\": (), ", ""),
        (RIG, "\"inner\", \"middle\"", "\"middle\", \"inner\""),
        (RIG, "\"hair\":     (accepts: [\"hair\"], count: Optional)", "\"hair\": (accepts: [\"hair\"], count: One)"),
        (RIG, "\"face\": (by_head: true)", "\"face\": ()"),
        (RIG, "\"skin\":   (size: 4", "\"skin\": (size: 5"),
        (QUARTER, "neck: (32, 24)", "neck: (32, 23)"),
        (QUARTER, "neck: (32, 24),", "neck: (32, 24), omits: [\"wings\"],"),
        (QUARTER, "neck: (32, 24),", "neck: (32, 24), default_pose_only: true,"),
        (QUARTER, "size: (28, 28)", "size: (28, 29)"),
        (QUARTER, "frames: 4", "frames: 6"),
        (QUARTER, "elevation: 8", "elevation: 9"),
        (QUARTER, "\"tail\":  (32, 42)", "\"tail\": (32, 41)"),
    ];
    for edit in breaking {
        assert!(!check(&[edit]).is_empty(), "{edit:?}");
    }
}
