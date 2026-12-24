use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
};

use charasprite::{
    Character, Library, PackageData, compat,
    format::{self, DataId, Direction, Display, Light},
    image::{RgbaImage, imageops},
};

const USAGE: &str = "\
使い方:
  charasprite-cli check  <character.ron>
  charasprite-cli render <character.ron> <output.png> [オプション]
  charasprite-cli sheet  <character.ron> <output.png> [オプション]
  charasprite-cli compat <公開済みのパッケージ> <新しいパッケージ>

キャラクターの隣の packages/ から素材を読みます。
render は1コマ、sheet は1つのポーズの全コマ(行が向き、列がフレーム)を書き出します。

オプション:
  --view <ID>          ビュー。1つしかなければ省略できる('@charasprite/base/humanoid-quarter')
  --pose <名前>        ポーズ(省略時は既定のポーズ)
  --direction <向き>   Down、Up、Left、Right など(render だけ。省略時は最初の向き)
  --time <ミリ秒>      経過時間(render だけ)
  --crop <名前>        ビューの crops で切り抜く
  --light <x,y,z,段>   光の来る方向と、落ち影の段数(例: -1,-1,2,1)";

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<()> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["check", character] => check(Path::new(character)),
        ["render", character, output, ref options @ ..] => {
            render(Path::new(character), Path::new(output), options, false)
        }
        ["sheet", character, output, ref options @ ..] => {
            render(Path::new(character), Path::new(output), options, true)
        }
        ["compat", old, new] => compare(Path::new(old), Path::new(new)),
        _ => Err(USAGE.into()),
    }
}

fn load(path: &Path) -> Result<Character> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let def = format::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let library = Library::load(path.with_file_name("packages"))?;
    for problem in library.warnings() {
        eprintln!("警告: {problem}");
    }
    for problem in library.excluded().values().flatten() {
        eprintln!("除外: {problem}");
    }
    Character::new(Arc::new(library), def).map_err(|problems| lines(&problems).into())
}

fn lines<T: ToString>(items: &[T]) -> String {
    let items: Vec<_> = items.iter().map(T::to_string).collect();
    items.join("\n")
}

fn check(path: &Path) -> Result<()> {
    let character = load(path)?;
    println!("{}: 骨組みのルールに合っています", path.display());
    for view in character.library().views_of(&character.def().rig) {
        let report = character.check_view(&view).unwrap_or_default();
        if report.undrawable.is_empty() {
            println!("{view}: 描けます");
        } else {
            println!("{view}: 描けません\n{}", lines(&report.undrawable));
        }
        if !report.omitted.is_empty() {
            let omitted = lines(&report.omitted).replace('\n', "、");
            println!("  このビューでは描かない部品: {omitted}");
        }
        for fallback in report.fallbacks {
            println!(
                "  ポーズ `{}` は `{}` で描きます {}",
                fallback.pose,
                fallback.used,
                lines(&fallback.causes).replace('\n', "、")
            );
        }
    }
    Ok(())
}

#[derive(Default)]
struct Options {
    view: Option<DataId>,
    pose: Option<String>,
    direction: Option<Direction>,
    time_ms: u64,
    crop: Option<String>,
    light: Option<Light>,
}

fn options(args: &[&str], sheet: bool) -> Result<Options> {
    let mut options = Options::default();
    let mut args = args.iter();
    while let Some(name) = args.next() {
        let value = *args
            .next()
            .ok_or_else(|| format!("{name} の値がありません"))?;
        match *name {
            "--view" => options.view = Some(value.parse()?),
            "--pose" => options.pose = Some(value.to_owned()),
            "--direction" if !sheet => {
                let found = Direction::ALL.into_iter().find(|d| d.to_string() == value);
                options.direction =
                    Some(found.ok_or_else(|| format!("向き `{value}` はありません"))?);
            }
            "--time" if !sheet => options.time_ms = value.parse()?,
            "--crop" => options.crop = Some(value.to_owned()),
            "--light" => {
                let parts: Vec<i32> = value
                    .split(',')
                    .map(|v| v.trim().parse())
                    .collect::<std::result::Result<_, _>>()?;
                let [x, y, z, steps] = parts[..] else {
                    return Err("--light は x,y,z,段 の形で書きます".into());
                };
                options.light = Some(Light {
                    direction: (x, y, z),
                    shadow_steps: steps.try_into()?,
                });
            }
            _ => return Err(format!("オプション {name} は使えません\n\n{USAGE}").into()),
        }
    }
    Ok(options)
}

fn render(path: &Path, output: &Path, args: &[&str], sheet: bool) -> Result<()> {
    let options = options(args, sheet)?;
    let character = load(path)?;
    let library = character.library();
    let rig_id = &character.def().rig;
    let view_id = match options.view {
        Some(view) => view,
        None => match &library.views_of(rig_id)[..] {
            [view] => view.clone(),
            [] => return Err("この骨組みのビューがありません".into()),
            views => return Err(format!("--view で選んでください\n{}", lines(views)).into()),
        },
    };
    let view = library.view(&view_id).ok_or("ビューがありません")?;
    let rig = library.rig(rig_id).ok_or("骨組みがありません")?;
    let pose = options.pose.unwrap_or_else(|| rig.default_pose.clone());
    let directions: Vec<_> = if sheet {
        view.directions.keys().copied().collect()
    } else {
        let first = view.directions.keys().next().copied();
        options.direction.or(first).into_iter().collect()
    };
    let mut display = Display {
        view: view_id.clone(),
        pose,
        direction: directions[0],
        time_ms: options.time_ms,
        light: options.light,
    };
    // 切り抜く位置は向きで変わるが、大きさはどれも同じ
    let areas = match &options.crop {
        Some(name) => directions
            .iter()
            .map(|direction| {
                display.direction = *direction;
                character.crop(&display, name)
            })
            .collect::<std::result::Result<Vec<_>, _>>()?,
        None => {
            let area = character.area(&view_id, &[&display.pose], &directions)?;
            vec![area; directions.len()]
        }
    };
    let (width, height) = areas[0].size();
    display.direction = directions[0];
    let first = character.render(&display, Some(areas[0]))?;
    let def = &view.poses[&first.pose];
    let columns = if sheet { def.frames } else { 1 };
    let mut image = RgbaImage::new(width * columns, height * directions.len() as u32);
    let mut shadow = image.clone();
    for (row, (direction, area)) in directions.iter().zip(&areas).enumerate() {
        for column in 0..columns {
            display.direction = *direction;
            if sheet {
                display.time_ms = u64::from(column) * u64::from(def.frame_ms.unwrap_or(0));
            }
            let cell = character.render(&display, Some(*area))?;
            let (x, y) = (i64::from(column * width), row as i64 * i64::from(height));
            imageops::replace(&mut image, &cell.image, x, y);
            imageops::replace(&mut shadow, &cell.shadow, x, y);
        }
    }
    image.save(output)?;
    let credits: Vec<_> = character.credits(&view_id)?;
    fs::write(output.with_file_name("credits.txt"), lines(&credits))?;
    println!(
        "{}: ポーズ {}、1コマ {width}x{height}",
        output.display(),
        first.pose
    );
    for (row, direction) in directions.iter().enumerate() {
        let ground = view
            .ground(&first.pose)
            .map(|(x, y)| (x - areas[row].min.0, y - areas[row].min.1));
        match ground {
            Some((x, y)) => println!("  {}行目: {direction}、足元 ({x}, {y})", row + 1),
            None => println!("  {}行目: {direction}", row + 1),
        }
    }
    if first.ground.is_some() {
        let shadow_path = output.with_extension("shadow.png");
        shadow.save(&shadow_path)?;
        println!("{}: 接地影", shadow_path.display());
    }
    Ok(())
}

fn compare(old: &Path, new: &Path) -> Result<()> {
    let read = |path: &Path| -> Result<PackageData> {
        PackageData::read(&PathBuf::from(path)).map_err(|problems| lines(&problems).into())
    };
    let breaking = compat::package(&read(old)?, &read(new)?);
    if breaking.is_empty() {
        println!("互換です");
        Ok(())
    } else {
        Err(format!("破壊的な変更があります\n{}", lines(&breaking)).into())
    }
}
