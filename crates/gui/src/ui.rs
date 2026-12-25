//! The Bevy UI. Rebuilds its contents from [`Wardrobe`] after every operation.

use std::time::Duration;

use bevy::{
    asset::RenderAssetUsages,
    input::keyboard::{Key, KeyboardInput},
    input_focus::{AutoFocus, FocusedInput},
    picking::hover::Hovered,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    text::{EditableText, TextCursorStyle},
    ui::{InteractionDisabled, Pressed},
    ui_widgets::{Activate, Button, ScrollArea, SelectAllOnFocus, TextInput},
    window::WindowResolution,
    winit::{UpdateMode, WinitSettings},
};
use charasprite::{
    format::{self, DataId, Direction, Shadow},
    image::RgbaImage,
};

use crate::wardrobe::{ColorTarget, Place, Preview, SHADOWS, Wardrobe};

const FONTS: &str = "'Yu Gothic UI', Meiryo, 'Hiragino Sans', 'Noto Sans CJK JP', sans-serif";
const BACKGROUND: Color = Color::srgb(0.11, 0.12, 0.14);
const PANEL: Color = Color::srgb(0.16, 0.17, 0.20);
const STAGE: Color = Color::srgb(0.55, 0.63, 0.55);
const BUTTON: Color = Color::srgb(0.23, 0.25, 0.29);
const HOVERED: Color = Color::srgb(0.30, 0.33, 0.38);
const PRESSED: Color = Color::srgb(0.18, 0.36, 0.58);
const SELECTED: Color = Color::srgb(0.20, 0.43, 0.70);
const TEXT: Color = Color::srgb(0.92, 0.93, 0.95);
const DIM: Color = Color::srgb(0.62, 0.65, 0.70);

#[derive(Resource)]
struct State(Wardrobe);

/// What a button does.
#[derive(Component, Clone)]
enum Action {
    Look(usize),
    Slot(Place),
    Component(DataId),
    Color(ColorTarget, format::Color),
    View(DataId),
    Pose(String),
    Direction(Direction),
    Shadow(Shadow),
    Reset,
    Save,
    /// Starts typing the name of a new look.
    Name,
    SaveAsNew,
    CancelName,
}

/// Where the name of a new look is typed.
#[derive(Component)]
struct NameField;

/// Added to [`NameField`] when Enter is pressed.
#[derive(Component)]
struct Entered;

/// A section whose contents are rebuilt.
#[derive(Component, Clone, Copy)]
enum Panel {
    /// Looks and slots.
    Tree,
    /// Directions, poses and so on.
    View,
    /// Components and colors.
    Parts,
    Message,
}

/// Where the character is shown.
#[derive(Component)]
struct Stage;

#[derive(Component)]
struct Sprite;

#[derive(Component)]
struct StageError;

#[derive(Component)]
struct Selected;

/// The art being shown.
#[derive(Resource, Default)]
struct Shown {
    preview: Option<Preview>,
    images: Vec<Handle<Image>>,
}

pub fn app(wardrobe: Wardrobe) -> App {
    let window = Window {
        title: "charasprite".to_owned(),
        resolution: WindowResolution::new(1120, 720),
        ..default()
    };
    let window = WindowPlugin {
        primary_window: Some(window),
        ..default()
    };
    // Update just often enough for the animation
    let frame = UpdateMode::reactive(Duration::from_millis(33));
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(window)
            .set(ImagePlugin::default_nearest()),
    )
    .insert_resource(ClearColor(BACKGROUND))
    .insert_resource(WinitSettings {
        focused_mode: frame,
        unfocused_mode: frame,
    })
    .insert_resource(State(wardrobe))
    .init_resource::<Shown>()
    .add_observer(act)
    .add_observer(finish_name)
    // After the keys pressed before Enter in the same frame are applied to the text
    .add_systems(Last, save_entered)
    .add_systems(Startup, setup)
    .add_systems(
        Update,
        (
            (fill_panels, draw).run_if(resource_changed::<State>),
            animate,
            tint_buttons,
        )
            .chain(),
    );
    app
}

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    let side = |width: f32| Node {
        width: px(width),
        flex_shrink: 0.0,
        flex_direction: FlexDirection::Column,
        row_gap: px(4),
        padding: px(12).all(),
        overflow: Overflow::scroll_y(),
        ..default()
    };
    let bar = Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(6),
        padding: px(12).all(),
        flex_shrink: 0.0,
        ..default()
    };
    commands.spawn((
        Node {
            // With percentages, it would grow with its contents beyond the window
            width: vw(100),
            height: vh(100),
            ..default()
        },
        children![
            (side(250.0), BackgroundColor(PANEL), ScrollArea, Panel::Tree),
            (
                Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    min_width: px(0),
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
                children![
                    (
                        Node {
                            flex_grow: 1.0,
                            flex_basis: px(0),
                            min_height: px(0),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(STAGE),
                        Stage,
                        children![
                            (
                                Node {
                                    position_type: PositionType::Absolute,
                                    ..default()
                                },
                                ImageNode::default(),
                                Sprite,
                            ),
                            (text("", 15.0, Color::BLACK), StageError),
                        ],
                    ),
                    (bar.clone(), Panel::View),
                    (
                        Node {
                            min_height: px(44),
                            ..bar
                        },
                        BackgroundColor(PANEL),
                        Panel::Message,
                    ),
                ],
            ),
            (
                side(320.0),
                BackgroundColor(PANEL),
                ScrollArea,
                Panel::Parts
            ),
        ],
    ));
}

fn text(content: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(content),
        TextFont {
            font: FontSource::families(FONTS),
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
    )
}

type Parent<'a> = ChildSpawnerCommands<'a>;

fn heading(parent: &mut Parent, label: &str) {
    parent.spawn((
        Node {
            margin: px(8).top(),
            flex_shrink: 0.0,
            ..default()
        },
        children![text(label, 13.0, DIM)],
    ));
}

struct Choice<'a> {
    label: &'a str,
    note: &'a str,
    selected: bool,
    enabled: bool,
    indent: usize,
}

impl<'a> Choice<'a> {
    fn new(label: &'a str, selected: bool) -> Self {
        Choice {
            label,
            note: "",
            selected,
            enabled: true,
            indent: 0,
        }
    }

    fn spawn(self, parent: &mut Parent, action: Action) {
        let color = if self.enabled { TEXT } else { DIM };
        let mut button = parent.spawn((
            Button,
            Hovered::default(),
            action,
            Node {
                flex_direction: FlexDirection::Column,
                flex_shrink: 0.0,
                margin: px(14.0 * self.indent as f32).left(),
                padding: UiRect::axes(px(10), px(5)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(BUTTON),
        ));
        if self.selected {
            button.insert(Selected);
        }
        if !self.enabled {
            button.insert(InteractionDisabled);
        }
        button.with_children(|button| {
            button.spawn(text(self.label, 15.0, color));
            if !self.note.is_empty() {
                let color = if self.selected { TEXT } else { DIM };
                button.spawn(text(self.note, 12.0, color));
            }
        });
    }
}

/// Arranges horizontally, wrapping when there is not enough room.
fn line(parent: &mut Parent, fill: impl FnOnce(&mut Parent)) {
    parent
        .spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            column_gap: px(6),
            row_gap: px(6),
            ..default()
        })
        .with_children(fill);
}

fn fill_panels(mut commands: Commands, state: Res<State>, panels: Query<(Entity, &Panel)>) {
    let wardrobe = &state.0;
    for (entity, panel) in &panels {
        let mut commands = commands.entity(entity);
        commands.despawn_children();
        commands.with_children(|parent| match panel {
            Panel::Tree => tree(parent, wardrobe),
            Panel::View => view(parent, wardrobe),
            Panel::Parts => parts(parent, wardrobe),
            Panel::Message => {
                parent.spawn(text(&wardrobe.message, 14.0, TEXT));
            }
        });
    }
}

fn tree(parent: &mut Parent, wardrobe: &Wardrobe) {
    heading(parent, "Looks");
    for (index, (name, changed)) in wardrobe.names().enumerate() {
        let choice = Choice {
            note: if changed { "not saved" } else { "" },
            ..Choice::new(name, index == wardrobe.current())
        };
        choice.spawn(parent, Action::Look(index));
    }
    heading(parent, "File");
    if let Some(name) = &wardrobe.naming {
        name_field(parent, name);
        line(parent, |parent| {
            Choice::new("Save", false).spawn(parent, Action::SaveAsNew);
            Choice::new("Cancel", false).spawn(parent, Action::CancelName);
        });
    } else {
        if wardrobe.is_changed() {
            let save = Choice {
                note: if wardrobe.loses_comments() {
                    "removes the comments in the file"
                } else {
                    ""
                },
                ..Choice::new("Save", false)
            };
            save.spawn(parent, Action::Save);
            Choice::new("Reset changes", false).spawn(parent, Action::Reset);
        }
        Choice::new("Save as a new look...", false).spawn(parent, Action::Name);
    }
    heading(parent, "Slots");
    for row in wardrobe.rows() {
        let worn = row.worn.join(", ");
        let choice = Choice {
            note: if worn.is_empty() { "empty" } else { &worn },
            indent: row.depth,
            ..Choice::new(&row.place.slot, wardrobe.selected() == Some(&row.place))
        };
        choice.spawn(parent, Action::Slot(row.place.clone()));
    }
}

fn name_field(parent: &mut Parent, name: &str) {
    parent.spawn((
        NameField,
        TextInput,
        EditableText::new(name),
        AutoFocus,
        SelectAllOnFocus,
        TextCursorStyle {
            color: TEXT,
            selection_color: SELECTED,
            ..default()
        },
        TextFont {
            font: FontSource::families(FONTS),
            font_size: FontSize::Px(15.0),
            ..default()
        },
        TextColor(TEXT),
        Node {
            width: percent(100),
            flex_shrink: 0.0,
            padding: UiRect::axes(px(8), px(5)),
            border: px(1).all(),
            border_radius: BorderRadius::all(px(4)),
            ..default()
        },
        BorderColor::all(DIM),
        BackgroundColor(BACKGROUND),
    ));
}

fn view(parent: &mut Parent, wardrobe: &Wardrobe) {
    line(parent, |parent| {
        for direction in wardrobe.directions() {
            let label = direction.to_string();
            Choice::new(&label, direction == wardrobe.direction())
                .spawn(parent, Action::Direction(direction));
        }
    });
    line(parent, |parent| {
        for (name, shadow) in SHADOWS {
            Choice::new(&format!("Shadow: {name}"), wardrobe.shadow == shadow)
                .spawn(parent, Action::Shadow(shadow));
        }
    });
    line(parent, |parent| {
        for pose in wardrobe.poses() {
            Choice::new(&pose, pose == wardrobe.pose()).spawn(parent, Action::Pose(pose.clone()));
        }
    });
    let views = wardrobe.views();
    if views.len() > 1 {
        line(parent, |parent| {
            for view in views {
                let selected = wardrobe.view() == Some(&view);
                Choice::new(view.name(), selected).spawn(parent, Action::View(view.clone()));
            }
        });
    }
}

fn parts(parent: &mut Parent, wardrobe: &Wardrobe) {
    if let Some(place) = wardrobe.selected() {
        heading(parent, &format!("Components: {}", place.slot));
    }
    for candidate in wardrobe.candidates() {
        let choice = Choice {
            note: candidate.note.as_deref().unwrap_or(""),
            enabled: candidate.allowed,
            ..Choice::new(candidate.component.name(), candidate.worn.is_some())
        };
        choice.spawn(parent, Action::Component(candidate.component.clone()));
    }
    let colors = wardrobe.colors();
    if !colors.is_empty() {
        heading(parent, "Colors");
    }
    for choice in colors {
        parent.spawn((
            Node {
                flex_shrink: 0.0,
                ..default()
            },
            children![text(&choice.label, 14.0, TEXT)],
        ));
        line(parent, |parent| {
            for swatch in choice.options {
                let [r, g, b] = swatch.color.0;
                let border = if swatch.selected { TEXT } else { PANEL };
                parent.spawn((
                    Button,
                    Action::Color(choice.target.clone(), swatch.color),
                    Node {
                        width: px(26),
                        height: px(22),
                        border: px(2).all(),
                        border_radius: BorderRadius::all(px(4)),
                        ..default()
                    },
                    BorderColor::all(border),
                    BackgroundColor(Color::srgb_u8(r, g, b)),
                ));
            }
        });
    }
}

fn act(
    activate: On<Activate>,
    actions: Query<&Action>,
    names: Query<&EditableText, With<NameField>>,
    mut state: ResMut<State>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    let wardrobe = &mut state.0;
    // The field is rebuilt after every operation
    if let Ok(name) = names.single() {
        wardrobe.naming = Some(name.value().to_string());
    }
    match action.clone() {
        Action::Look(index) => wardrobe.choose(index),
        Action::Slot(place) => wardrobe.select(place),
        Action::Component(component) => wardrobe.toggle(&component),
        Action::Color(target, color) => wardrobe.set_color(&target, color),
        Action::View(view) => wardrobe.set_view(view),
        Action::Pose(pose) => wardrobe.set_pose(pose),
        Action::Direction(direction) => wardrobe.set_direction(direction),
        Action::Shadow(shadow) => wardrobe.shadow = shadow,
        Action::Reset => wardrobe.reset(),
        Action::Save => wardrobe.save(),
        Action::Name => wardrobe.start_naming(),
        Action::SaveAsNew => wardrobe.save_as_new(),
        Action::CancelName => wardrobe.cancel_naming(),
    }
}

/// Enter saves the look with the typed name, and Escape cancels.
fn finish_name(
    key: On<FocusedInput<KeyboardInput>>,
    mut commands: Commands,
    names: Query<&EditableText, With<NameField>>,
    mut state: ResMut<State>,
) {
    let Ok(name) = names.get(key.focused_entity) else {
        return;
    };
    // While an IME is converting text, the keys belong to it
    if !key.input.state.is_pressed() || name.is_composing() {
        return;
    }
    match key.input.logical_key {
        Key::Enter => drop(commands.entity(key.focused_entity).insert(Entered)),
        Key::Escape => state.0.cancel_naming(),
        _ => {}
    }
}

fn save_entered(names: Query<&EditableText, Added<Entered>>, mut state: ResMut<State>) {
    if let Ok(name) = names.single() {
        let wardrobe = &mut state.0;
        wardrobe.naming = Some(name.value().to_string());
        wardrobe.save_as_new();
    }
}

/// Redraws the character.
fn draw(
    state: Res<State>,
    mut shown: ResMut<Shown>,
    mut images: ResMut<Assets<Image>>,
    mut error: Single<&mut Text, With<StageError>>,
) {
    let result = state.0.preview();
    error.0 = result.as_ref().err().cloned().unwrap_or_default();
    let mut preview = result.ok();
    let frames = preview.as_mut().map(|p| std::mem::take(&mut p.frames));
    shown.images = frames
        .into_iter()
        .flatten()
        .map(|frame| images.add(texture(frame)))
        .collect();
    shown.preview = preview;
}

fn texture(image: RgbaImage) -> Image {
    let size = Extent3d {
        width: image.width(),
        height: image.height(),
        depth_or_array_layers: 1,
    };
    Image::new(
        size,
        TextureDimension::D2,
        image.into_raw(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Places the current frame so that the canvas is centered.
fn animate(
    time: Res<Time>,
    shown: Res<Shown>,
    stage: Single<&ComputedNode, With<Stage>>,
    sprite: Single<(&mut Node, &mut ImageNode), With<Sprite>>,
) {
    let (mut node, mut image) = sprite.into_inner();
    let (Some(preview), false) = (&shown.preview, shown.images.is_empty()) else {
        node.display = Display::None;
        return;
    };
    let index = time.elapsed().as_millis() / u128::from(preview.frame_ms);
    let handle = &shown.images[(index % shown.images.len() as u128) as usize];
    if image.image != *handle {
        image.image = handle.clone();
    }
    let canvas = Vec2::new(preview.canvas.0 as f32, preview.canvas.1 as f32);
    let origin = Vec2::new(preview.origin.0 as f32, preview.origin.1 as f32);
    // Scale by whole screen pixels to keep pixels even. Leave a margin for art that extends beyond the canvas
    let scale = (stage.size / (canvas * 1.25))
        .min_element()
        .floor()
        .max(1.0);
    let corner = ((stage.size - canvas * scale) / 2.0).round() - origin * scale;
    let corner = corner * stage.inverse_scale_factor;
    let next = Node {
        display: Display::Flex,
        left: px(corner.x),
        top: px(corner.y),
        width: px(preview.size.0 as f32 * scale * stage.inverse_scale_factor),
        height: px(preview.size.1 as f32 * scale * stage.inverse_scale_factor),
        ..node.clone()
    };
    node.set_if_neq(next);
}

type ButtonState<'a> = (
    &'a Hovered,
    Has<Pressed>,
    Has<Selected>,
    Has<InteractionDisabled>,
    &'a mut BackgroundColor,
);

fn tint_buttons(mut buttons: Query<ButtonState, With<Button>>) {
    for (hovered, pressed, selected, disabled, mut background) in &mut buttons {
        let color = match (pressed, selected, hovered.get()) {
            _ if disabled && !selected => PANEL,
            (true, ..) if !disabled => PRESSED,
            (_, true, _) => SELECTED,
            (_, _, true) => HOVERED,
            _ => BUTTON,
        };
        background.set_if_neq(BackgroundColor(color));
    }
}
