//! The main menu, the wait while the forest grows, the pause menu and "How to play".

use bevy::{
    input_focus::tab_navigation::{TabGroup, TabIndex},
    prelude::*,
    text::{EditableText, EditableTextFilter, FontSize, TextCursorStyle, TextEdit},
    ui_widgets::TextInput,
};
use session::{Command, Loading, Screen};
use world::{FOREST_AGE, FOREST_AGE_MAX, GOAL, YEAR, species};

use crate::{
    actions::{Acting, Action},
    canvas, growth,
    pages::Page,
    sound::VolumeSlider,
    style::*,
    words,
};

/// Worlds are numbered below this. The world keeps only that much of a seed.
const SEEDS: u32 = 1_000_000;

/// What the main menu is set to. It survives a game, so the next one starts from the same choice.
#[derive(Resource, Default)]
pub struct Choice {
    pub species: u32,
}

#[derive(Component)]
struct SeedField;

#[derive(Component)]
struct GrowthBar;

#[derive(Component)]
struct GrowthText;

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Choice>()
            .add_systems(OnEnter(Screen::Menu), main_menu)
            .add_systems(OnEnter(Screen::Growing), growing_screen)
            .add_systems(Update, (act.after(Acting), show_growth.run_if(resource_exists::<Loading>)));
    }
}

pub fn random_seed() -> u32 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    // The last digits of a clock can be coarse, so mix in the whole of it.
    (now.as_nanos() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(32) as u32 % SEEDS
}

/// A full screen over the scene's own view of the forest, dimmed so that words stay readable.
fn screen(commands: &mut Commands, on: Screen, content: impl FnOnce(&mut ChildSpawnerCommands)) {
    commands.spawn((
        DespawnOnExit(on),
        Node { width: percent(100), height: percent(100), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..column(16.0) },
        BackgroundColor(Color::srgba(0.02, 0.04, 0.03, 0.45)),
        TabGroup::new(0),
    )).with_children(content);
}

fn main_menu(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let can_continue = session::save_path().exists();
    screen(&mut commands, Screen::Menu, |menu| {
        menu.spawn((Node { align_items: AlignItems::Center, ..column(4.0) }, Pickable::IGNORE)).with_children(|title| {
            title.spawn((bold("Plant Life Simulator", 46.0, TEXT), TextShadow { offset: Vec2::splat(2.0), color: Color::BLACK.with_alpha(0.6) }));
            title.spawn((text("One seed in a wild forest. Learn from the old trees, and raise a family of your own.", 17.0, TEXT), TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK.with_alpha(0.8) }));
        });
        menu.spawn((Node { column_gap: px(16), ..default() }, Pickable::IGNORE)).with_children(|cards| {
            let chosen: [fn(&crate::facts::Facts) -> bool; 3] = [|f| f.chosen == 0, |f| f.chosen == 1, |f| f.chosen == 2];
            for (i, info) in species().iter().enumerate() {
                let (ground, hint) = words::habitat(info.habitat);
                let picture = images.add(canvas::habitat(info.habitat, 488, 220).into_image());
                let mut card = cards.spawn((
                    padded(Node { width: px(270), ..column(5.0) }),
                    Card(chosen.get(i).copied().unwrap_or(|_| false)),
                    bevy::ui_widgets::Button,
                    Action::ChooseSpecies(i as u32),
                    bevy::picking::hover::Hovered::default(),
                    TabIndex(0),
                    Outline::new(px(2), px(2), Color::NONE),
                ));
                card.with_children(|card| {
                    card.spawn((
                        ImageNode::new(picture),
                        Node { width: px(244), height: px(110), border_radius: BorderRadius::all(px(6)), ..default() },
                        Pickable::IGNORE,
                    ));
                    card.spawn((Node { align_items: AlignItems::Baseline, ..row(8.0) }, Pickable::IGNORE)).with_children(|names| {
                        names.spawn(bold(&info.name, 20.0, TEXT));
                        names.spawn(text(&info.latin, BODY, MUTED));
                    });
                    card.spawn(bold(ground, BODY, LEAF));
                    card.spawn(text(hint, BODY, TEXT));
                });
            }
        });
        menu.spawn(padded(row(10.0))).with_children(|line| {
            line.spawn(text("World number", BODY, MUTED));
            line.spawn((
                Node { width: px(92), padding: UiRect::axes(px(8), px(5)), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(5)), ..default() },
                TextInput,
                EditableText { max_characters: Some(6), ..EditableText::new(random_seed().to_string()) },
                EditableTextFilter::new(|c| c.is_ascii_digit()),
                TextCursorStyle { color: TEXT, selection_color: LEAF.with_alpha(0.4), ..default() },
                bold_font(HEAD),
                TextColor(TEXT),
                BorderColor::all(EDGE),
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.35)),
                Outline::new(px(2), px(1), Color::NONE),
                TabIndex(0),
                SeedField,
            ));
            menu_small(line, "Another", Action::RollSeed);
            line.spawn(text("The same number always gives the same land.", SMALL, MUTED));
        });
        menu.spawn((row(10.0), Pickable::IGNORE)).with_children(|line| {
            menu_button(line, "New game", Action::NewGame, true);
            if can_continue { menu_button(line, "Continue", Action::Continue, false); }
            menu_button(line, "How to play", Action::Open(Page::HowTo), false);
            menu_button(line, "Quit", Action::Quit, false);
        });
    });
}

/// A small button that Tab can reach.
fn menu_small(line: &mut ChildSpawnerCommands, words: &str, action: Action) {
    text_button(line, words, action, false).insert(TabIndex(0));
}

fn bold_font(size: f32) -> TextFont {
    TextFont { font: BOLD.into(), font_size: FontSize::Px(size), ..default() }
}

fn act(
    mut actions: MessageReader<Action>,
    mut choice: ResMut<Choice>,
    mut field: Query<&mut EditableText, With<SeedField>>,
    mut commands: MessageWriter<Command>,
    mut exit: MessageWriter<AppExit>,
) {
    for action in actions.read() {
        match *action {
            Action::ChooseSpecies(species) => choice.species = species,
            Action::RollSeed => if let Ok(mut field) = field.single_mut() {
                field.editor_mut().set_text(&random_seed().to_string());
                field.queue_edit(TextEdit::TextEnd(false));
            },
            Action::NewGame => {
                let typed = field.single().ok().and_then(|f| f.value().to_string().parse().ok());
                commands.write(Command::Start { seed: typed.unwrap_or_else(random_seed), species: choice.species });
            }
            Action::Continue => { commands.write(Command::Load); }
            Action::Quit => { exit.write(AppExit::Success); }
            _ => {}
        }
    }
}

fn growing_screen(mut commands: Commands) {
    screen(&mut commands, Screen::Growing, |menu| {
        menu.spawn(panel(Node { width: px(560), padding: UiRect::all(px(24)), ..column(12.0) })).with_children(|panel| {
            panel.spawn(bold("The forest is growing", 26.0, TEXT));
            panel.spawn(text(format!("Wild trees live and die here for {} years before your seed lands.", FOREST_AGE / YEAR), 15.0, MUTED));
            panel.spawn((
                Node { width: percent(100), height: px(12), border_radius: BorderRadius::MAX, ..default() },
                BackgroundColor(RAIL),
            )).with_child((
                GrowthBar,
                Node { width: percent(0), height: percent(100), border_radius: BorderRadius::MAX, ..default() },
                BackgroundColor(LEAF),
            ));
            panel.spawn((GrowthText, text("", BODY, MUTED)));
            panel.spawn(text("The trees that are still standing when you arrive are the ones that grew the right way for their soil. Watch where their roots go.", 15.0, TEXT));
            panel.spawn(Node { justify_content: JustifyContent::FlexEnd, ..default() }).with_children(|line| {
                menu_small(line, "Cancel", Action::CancelGrowing);
            });
        });
    });
}

fn show_growth(loading: Res<Loading>, mut bar: Query<&mut Node, With<GrowthBar>>, mut words: Query<&mut Text, With<GrowthText>>) {
    let day = loading.day();
    for mut node in &mut bar { node.width = percent(day as f32 * 100.0 / FOREST_AGE_MAX as f32) }
    for mut text in &mut words {
        let now = if day < FOREST_AGE { format!("Day {day}") } else { format!("Day {day}. Waiting for every kind of tree to grow up.") };
        if text.0 != now { text.0 = now }
    }
}

pub fn pause_page(parent: &mut ChildSpawnerCommands) {
    parent.spawn(edged(Node { width: px(330), padding: UiRect::all(px(22)), ..column(9.0) }, SOLID, EDGE)).with_children(|page| {
        page.spawn((bold("Paused", 26.0, TEXT), Node { margin: UiRect::bottom(px(4)), ..default() }));
        menu_button(page, "Resume", Action::ClosePage, true);
        menu_button(page, "Save", Action::Save, false);
        menu_button(page, "How to play", Action::Open(Page::HowTo), false);
        menu_button(page, "Save and leave", Action::SaveAndLeave, false);
        menu_button(page, "Leave without saving", Action::Leave, false);
        page.spawn((Node { margin: UiRect::top(px(6)), ..row(10.0) }, Pickable::IGNORE)).with_children(|line| {
            line.spawn(text("Volume", BODY, MUTED));
            growth::slider(line, VolumeSlider);
        });
        page.spawn(live_text(|f| format!("World number {}", f.seed), SMALL, MUTED));
    });
}

pub fn how_to_page(parent: &mut ChildSpawnerCommands) {
    parent.spawn(edged(Node { width: px(980), padding: UiRect::all(px(24)), ..column(14.0) }, SOLID, EDGE)).with_children(|page| {
        page.spawn(bold("How to play", 26.0, TEXT));
        page.spawn((Node { column_gap: px(32), ..default() }, Pickable::IGNORE)).with_children(|sides| {
            sides.spawn((Node { flex_basis: px(0), flex_grow: 1.0, ..column(10.0) }, Pickable::IGNORE)).with_children(|left| {
                let goal = format!("Your seed must grow up, fruit, and spread seeds until {GOAL} of its young have become saplings. If your plant dies first, you lose.");
                for (head, body) in [
                    ("The goal", goal.as_str()),
                    ("Learn from old trees", "Each kind of tree has a way of growing that suits its soil. The mature trees around you already do it. Fly to one of your kind, look at it underground, and read how it differs from you."),
                    ("Then grow like it", "First your seed needs roots that find water and minerals. Then you can upgrade its shoot to open the first leaf. Click a node, choose Extend or Split, and click the glowing points that it should grow to. Upgrade a node to split it further. Shape your roots like theirs."),
                    ("Earn and spend", "Leaves catch sunlight and carbon dioxide. Roots bring in water, nitrogen, phosphorus and potassium. Every move costs some of them. Now and then a node grows by itself, but far too seldom to live on."),
                    ("Mind the seasons", "A year has four seasons of ten days. Oak and birch drop their leaves in autumn, sleep through the winter and open new leaves in spring, all on sunlight they have saved. Pine keeps its needles. Watch the forecast for storms, frost and dry spells."),
                    ("Find the patches", "Minerals lie in coloured patches and water in springs. Rest the mouse on one underground to see how much it holds. Your own hidden roots show in blue, and your rivals' roots flash in pink every 5 seconds."),
                ] {
                    left.spawn((column(1.0), Pickable::IGNORE)).with_children(|one| {
                        one.spawn(bold(head, 15.0, LEAF));
                        one.spawn(text(body, BODY, TEXT));
                    });
                }
            });
            sides.spawn((Node { width: px(410), ..column(3.5) }, Pickable::IGNORE)).with_children(|right| {
                right.spawn(bold("Mouse and keys", 15.0, LEAF));
                for (key, what) in KEYS {
                    right.spawn((row(10.0), Pickable::IGNORE)).with_children(|line| {
                        line.spawn((bold(key, BODY, TEXT), Node { width: px(136), flex_shrink: 0.0, ..default() }));
                        line.spawn(text(what, BODY, MUTED));
                    });
                }
            });
        });
        page.spawn((Node { justify_content: JustifyContent::FlexEnd, ..default() }, Pickable::IGNORE)).with_children(|line| {
            menu_button(line, "Got it", Action::ClosePage, true);
        });
    });
}

const KEYS: [(&str, &str); 23] = [
    ("Right drag", "Look around, and turn the cut"),
    ("Middle drag, WASD", "Move the camera"),
    ("Wheel, Q, E", "Move closer or further away"),
    ("F", "Go back to your plant"),
    ("Click", "Pick a node, or inspect a wild plant"),
    ("Tab", "Look underground"),
    ("[ and ]", "Turn the cut through the ground"),
    ("O", "Next soil colouring"),
    ("V", "Find a mature tree of your kind"),
    ("G", "Extend the picked node: click a glowing point"),
    ("B", "Split it: click a point for each new end"),
    ("U", "Upgrade it"),
    ("Enter", "Split to the points chosen so far"),
    ("N", "Pick your next end"),
    ("X", "Cut it off"),
    ("Space", "Pause"),
    ("1 to 6", "Speed of time"),
    ("T", "Auto mode on or off: the computer plays"),
    ("M", "Sound on or off"),
    ("H", "This page"),
    ("Esc", "Pause menu"),
    ("Tab in menus", "Next button"),
    ("Enter in menus", "Press the button"),
];
