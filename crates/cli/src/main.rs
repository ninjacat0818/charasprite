use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use charasprite::{
    Character, PackageData, Project, compat,
    format::{DataId, Direction, Display, Shadow},
    image::{RgbaImage, imageops},
};

const USAGE: &str = "\
Usage:
  charasprite-cli check  <file>
  charasprite-cli render <file> <output.png> [options]
  charasprite-cli sheet  <file> <output.png> [options]
  charasprite-cli compat <folder of the published version> <folder of the new version>

<file> is <name.chara-look.yaml> or <name.chara.yaml>. For a character, check checks all of its looks,
and render and sheet draw its default look.
The file must be in the folder of a project, which has charasprite.yaml and packages/.
render writes one frame, and sheet writes every frame of one pose (rows are directions, columns are frames).

Options:
  --view <ID>              View. Can be omitted if there is only one ('@charasprite/base/humanoid-quarter-48-48')
  --pose <name>            Pose (default: the default pose)
  --direction <direction>  Down, Up, Left, Right and so on (render only; default: the first direction)
  --time <ms>              Elapsed time (render only)
  --crop <name>            Crop with the view's crops
  --shadow <shadow>        Drawn (default), Off, or x,y,z,depth to compute shadows from a light
                           (example: -1,-1,2,1)";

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

const CHARACTER: &str = ".chara.yaml";
const LOOK: &str = ".chara-look.yaml";

/// Reads the project that contains the file.
fn project(path: &Path) -> Result<Project> {
    let folder = match path.parent() {
        Some(folder) if folder != Path::new("") => folder,
        _ => Path::new("."),
    };
    let project = Project::load(folder)?;
    let library = project.library();
    for problem in library.warnings() {
        eprintln!("warning: {problem}");
    }
    for problem in library.excluded().values().flatten() {
        eprintln!("excluded: {problem}");
    }
    for problem in project.problems() {
        eprintln!("problem: {problem}");
    }
    Ok(project)
}

/// The looks that the file stands for: itself, or those of the character with the default one first.
fn looks(project: &Project, path: &Path) -> Result<Vec<String>> {
    let file = path.file_name().unwrap_or_default().to_string_lossy();
    let unreadable = || format!("{}: does not exist or cannot be read", path.display());
    if let Some(name) = file.strip_suffix(LOOK) {
        project.looks().get(name).ok_or_else(unreadable)?;
        return Ok(vec![name.to_owned()]);
    }
    let Some(name) = file.strip_suffix(CHARACTER) else {
        let path = path.display();
        return Err(format!("{path}: the name must end with `{CHARACTER}` or `{LOOK}`").into());
    };
    let default = &project
        .characters()
        .get(name)
        .ok_or_else(unreadable)?
        .default;
    let own = project.looks().iter().filter(|(_, l)| l.character == name);
    let mut names: Vec<_> = own.map(|(name, _)| name.clone()).collect();
    names.sort_by_key(|name| name != default);
    if names.first() != Some(default) {
        return Err(format!("character `{name}` has no look `{default}`").into());
    }
    Ok(names)
}

fn open(project: &Project, look: &str) -> Result<Character> {
    let opened = project.open(look).ok_or("the look does not exist")?;
    opened.map_err(|problems| format!("{look}{LOOK}:\n{}", lines(&problems)).into())
}

fn lines<T: ToString>(items: &[T]) -> String {
    let items: Vec<_> = items.iter().map(T::to_string).collect();
    items.join("\n")
}

fn check(path: &Path) -> Result<()> {
    let project = project(path)?;
    let errors = project.library().check_shadows();
    let mut failed = !project.problems().is_empty();
    for look in looks(&project, path)? {
        match open(&project, &look) {
            Ok(character) => report(&look, &character),
            Err(error) => {
                eprintln!("{error}");
                failed = true;
            }
        }
    }
    if !errors.is_empty() {
        return Err(lines(&errors).into());
    }
    if failed {
        return Err("there are problems".into());
    }
    Ok(())
}

fn report(look: &str, character: &Character) {
    println!("{look}{LOOK}: follows the rules of the rig and the character");
    for view in character.library().views_of(character.rig()) {
        let report = character.check_view(&view).unwrap_or_default();
        if report.undrawable.is_empty() {
            println!("{view}: can be drawn");
        } else {
            println!("{view}: cannot be drawn\n{}", lines(&report.undrawable));
        }
        if !report.unshaded.is_empty() {
            let unshaded = lines(&report.unshaded).replace('\n', ", ");
            println!("  components without drawn shadows: {unshaded}");
        }
        if !report.omitted.is_empty() {
            let omitted = lines(&report.omitted).replace('\n', ", ");
            println!("  components not drawn in this view: {omitted}");
        }
        for fallback in report.fallbacks {
            println!(
                "  pose `{}` is drawn as `{}` {}",
                fallback.pose,
                fallback.used,
                lines(&fallback.causes).replace('\n', ", ")
            );
        }
    }
}

#[derive(Default)]
struct Options {
    view: Option<DataId>,
    pose: Option<String>,
    direction: Option<Direction>,
    time_ms: u64,
    crop: Option<String>,
    shadow: Shadow,
}

fn options(args: &[&str], sheet: bool) -> Result<Options> {
    let mut options = Options::default();
    let mut args = args.iter();
    while let Some(name) = args.next() {
        let value = *args
            .next()
            .ok_or_else(|| format!("{name} requires a value"))?;
        match *name {
            "--view" => options.view = Some(value.parse()?),
            "--pose" => options.pose = Some(value.to_owned()),
            "--direction" if !sheet => {
                let found = Direction::ALL.into_iter().find(|d| d.to_string() == value);
                options.direction =
                    Some(found.ok_or_else(|| format!("direction `{value}` does not exist"))?);
            }
            "--time" if !sheet => options.time_ms = value.parse()?,
            "--crop" => options.crop = Some(value.to_owned()),
            "--shadow" => options.shadow = shadow(value)?,
            _ => return Err(format!("unknown option {name}\n\n{USAGE}").into()),
        }
    }
    Ok(options)
}

fn shadow(value: &str) -> Result<Shadow> {
    match value {
        "Drawn" => return Ok(Shadow::Drawn),
        "Off" => return Ok(Shadow::Off),
        _ => {}
    }
    let parts: std::result::Result<Vec<i32>, _> =
        value.split(',').map(|v| v.trim().parse()).collect();
    match parts.as_deref() {
        Ok([x, y, z, depth]) if *depth >= 0 => Ok(Shadow::Computed {
            light: (*x, *y, *z),
            depth: depth.unsigned_abs(),
        }),
        _ => Err("--shadow must be Drawn, Off or x,y,z,depth".into()),
    }
}

fn render(path: &Path, output: &Path, args: &[&str], sheet: bool) -> Result<()> {
    let options = options(args, sheet)?;
    let project = project(path)?;
    let character = open(&project, &looks(&project, path)?[0])?;
    let library = character.library();
    let rig_id = character.rig();
    let view_id = match options.view {
        Some(view) => character.resolve(&view),
        None => match &library.views_of(rig_id)[..] {
            [view] => view.clone(),
            [] => return Err("this rig has no view".into()),
            views => return Err(format!("choose one with --view\n{}", lines(views)).into()),
        },
    };
    let view = library.view(&view_id).ok_or("the view does not exist")?;
    let rig = library.rig(rig_id).ok_or("the rig does not exist")?;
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
        shadow: options.shadow,
    };
    // The position of a crop depends on the direction, but its size is always the same
    let bounds = match &options.crop {
        Some(name) => directions
            .iter()
            .map(|direction| {
                display.direction = *direction;
                character.crop(&display, name)
            })
            .collect::<std::result::Result<Vec<_>, _>>()?,
        None => {
            let bound = character.bounds(&view_id, &[&display.pose], &directions)?;
            vec![bound; directions.len()]
        }
    };
    let (width, height) = bounds[0].size();
    display.direction = directions[0];
    let first = character.render(&display, Some(bounds[0]))?;
    let def = &view.poses[&first.pose];
    let columns = if sheet { def.frames } else { 1 };
    let mut image = RgbaImage::new(width * columns, height * directions.len() as u32);
    let mut shadow = image.clone();
    for (row, (direction, bound)) in directions.iter().zip(&bounds).enumerate() {
        for column in 0..columns {
            display.direction = *direction;
            if sheet {
                display.time_ms = u64::from(column) * u64::from(def.frame_ms.unwrap_or(0));
            }
            let cell = character.render(&display, Some(*bound))?;
            // Columns are in the order of the frames, not of the playback
            let column = if sheet { cell.frame } else { 0 };
            let (x, y) = (i64::from(column * width), row as i64 * i64::from(height));
            imageops::replace(&mut image, &cell.image, x, y);
            imageops::replace(&mut shadow, &cell.shadow, x, y);
        }
    }
    image.save(output)?;
    let credits: Vec<_> = character.credits(&view_id)?;
    fs::write(output.with_file_name("credits.txt"), lines(&credits))?;
    println!(
        "{}: pose {}, frame size {width}x{height}",
        output.display(),
        first.pose
    );
    for (row, direction) in directions.iter().enumerate() {
        let ground = view
            .ground(&first.pose)
            .map(|(x, y)| (x - bounds[row].min.0, y - bounds[row].min.1));
        match ground {
            Some((x, y)) => println!("  row {}: {direction}, ground ({x}, {y})", row + 1),
            None => println!("  row {}: {direction}", row + 1),
        }
    }
    if first.ground.is_some() {
        let shadow_path = output.with_extension("shadow.png");
        shadow.save(&shadow_path)?;
        println!("{}: ground shadow", shadow_path.display());
    }
    Ok(())
}

fn compare(old: &Path, new: &Path) -> Result<()> {
    let read = |path: &Path| -> Result<PackageData> {
        PackageData::read(&PathBuf::from(path)).map_err(|problems| lines(&problems).into())
    };
    let breaking = compat::package(&read(old)?, &read(new)?);
    if breaking.is_empty() {
        println!("the version bump fits the changes");
        Ok(())
    } else {
        Err(format!(
            "cannot be published with this version bump\n{}",
            lines(&breaking)
        )
        .into())
    }
}
