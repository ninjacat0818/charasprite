mod args;

use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use charasprite::{
    Character, PackageData, Project, compat,
    format::{Direction, Display},
    image::{RgbaImage, imageops},
};
use charasprite_package::{Checksum, PackageFiles};
use clap::Parser;

use args::{Cli, Command, Drawing};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> Result<()> {
    match command {
        Command::Check { file } => check(&file),
        Command::Render {
            drawing,
            direction,
            time,
        } => draw(&drawing, Frames::One { direction, time }),
        Command::Sheet { drawing } => draw(&drawing, Frames::All),
        Command::Compat { old, new } => compare(&old, &new),
        Command::Pack { folder, output } => pack(&folder, output),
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

enum Frames {
    One {
        direction: Option<Direction>,
        time: u64,
    },
    /// Every frame of the pose in every direction.
    All,
}

fn draw(drawing: &Drawing, frames: Frames) -> Result<()> {
    let (path, output) = (&drawing.file, &drawing.output);
    let sheet = matches!(frames, Frames::All);
    let project = project(path)?;
    let character = open(&project, &looks(&project, path)?[0])?;
    let library = character.library();
    let rig_id = character.rig();
    let view_id = match &drawing.view {
        Some(view) => character.resolve(view),
        None => match &library.views_of(rig_id)[..] {
            [view] => view.clone(),
            [] => return Err("this rig has no view".into()),
            views => return Err(format!("choose one with --view\n{}", lines(views)).into()),
        },
    };
    let view = library.view(&view_id).ok_or("the view does not exist")?;
    let rig = library.rig(rig_id).ok_or("the rig does not exist")?;
    let pose = drawing.pose.as_ref().unwrap_or(&rig.default_pose).clone();
    let (directions, time_ms): (Vec<_>, _) = match frames {
        Frames::All => (view.directions.keys().copied().collect(), 0),
        Frames::One { direction, time } => {
            let first = view.directions.keys().next().copied();
            (direction.or(first).into_iter().collect(), time)
        }
    };
    let mut display = Display {
        view: view_id.clone(),
        pose,
        direction: directions[0],
        time_ms,
        shadow: drawing.shadow,
    };
    // The position of a crop depends on the direction, but its size is always the same
    let bounds = match &drawing.crop {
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

fn pack(folder: &Path, output: Option<PathBuf>) -> Result<()> {
    // Finds files with wrong names, which would only be left out of the archive
    PackageData::read(folder).map_err(|problems| lines(&problems))?;
    let (files, left_out) = PackageFiles::from_folder(folder)?;
    let archive = files.to_archive()?;
    let output = output.unwrap_or_else(|| PathBuf::from(files.archive_name()));
    fs::write(&output, &archive).map_err(|e| format!("{}: {e}", output.display()))?;
    for path in left_out {
        eprintln!("left out: {path}");
    }
    let manifest = files.manifest();
    println!("{} {}: {}", manifest.id, manifest.version, output.display());
    println!("files: {}, bytes: {}", files.iter().count(), archive.len());
    println!("checksum: {}", Checksum::of(&archive));
    println!("content hash: {}", files.content_hash());
    Ok(())
}
