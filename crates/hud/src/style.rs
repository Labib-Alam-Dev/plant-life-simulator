//! The look of every screen: colours, text, panels, buttons, bars and tooltips.
//!
//! Sizes are for a window 1280 by 720, and `UiScale` fits them to the real one.

use bevy::{
    asset::{load_internal_binary_asset, uuid_handle},
    input_focus::{InputFocus, InputFocusVisible, tab_navigation::TabIndex},
    picking::hover::Hovered,
    prelude::*,
    text::{FontSize, LineHeight},
    ui::{InteractionDisabled, Pressed},
    ui_widgets::Button,
    window::PrimaryWindow,
};

use crate::{actions::Action, facts::Facts};

pub const PANEL: Color = Color::srgba(0.055, 0.080, 0.065, 0.965);
/// For what lies over other panels or words.
pub const SOLID: Color = Color::srgb(0.060, 0.086, 0.070);
pub const EDGE: Color = Color::srgba(0.90, 0.94, 0.80, 0.14);
pub const RAIL: Color = Color::srgba(0.90, 0.94, 0.80, 0.13);
pub const TEXT: Color = Color::srgb(0.95, 0.94, 0.88);
pub const MUTED: Color = Color::srgb(0.73, 0.76, 0.67);
pub const LEAF: Color = Color::srgb(0.60, 0.80, 0.40);
pub const SUGAR: Color = Color::srgb(0.95, 0.80, 0.42);
pub const WARN: Color = Color::srgb(0.97, 0.72, 0.32);
pub const DANGER: Color = Color::srgb(0.97, 0.50, 0.40);
pub const WATER: Color = Color::srgb(0.43, 0.71, 0.93);
pub const NITROGEN: Color = Color::srgb(0.86, 0.90, 0.42);
pub const PHOSPHORUS: Color = Color::srgb(0.94, 0.53, 0.42);
pub const CARBON: Color = Color::srgb(0.72, 0.84, 0.80);
pub const POTASSIUM: Color = Color::srgb(0.80, 0.55, 0.95);
pub const SOIL: Color = Color::srgb(0.34, 0.25, 0.18);
pub const ROOT: Color = Color::srgb(0.90, 0.78, 0.60);
pub const BARK: Color = Color::srgb(0.62, 0.52, 0.42);
const INK: Color = Color::srgb(0.07, 0.11, 0.06);
// Solid, because some buttons lie straight on a bright landscape.
const BUTTON: Color = Color::srgb(0.28, 0.31, 0.26);
const BUTTON_HOVER: Color = Color::srgb(0.37, 0.40, 0.34);
const BUTTON_PRESSED: Color = Color::srgb(0.45, 0.48, 0.41);
const BUTTON_OFF: Color = Color::srgb(0.17, 0.20, 0.17);

const REGULAR: Handle<Font> = uuid_handle!("6f0d5a4e-0f6b-4d0b-9d8e-1b5a8f1f4c01");
pub const BOLD: Handle<Font> = uuid_handle!("6f0d5a4e-0f6b-4d0b-9d8e-1b5a8f1f4c02");

pub const SMALL: f32 = 12.0;
pub const BODY: f32 = 13.5;
pub const HEAD: f32 = 16.0;

/// Text that follows the game. It is written again only when the words change.
#[derive(Component)]
pub struct Live(pub fn(&Facts) -> String);

/// A colour that follows the game: text if the node has any, or else the background.
#[derive(Component)]
pub struct LiveColor(pub fn(&Facts) -> Color);

/// The filled part of a bar, 0 to 1 wide.
#[derive(Component)]
pub struct LiveBar(pub fn(&Facts) -> f32);

/// Takes a node out of the layout while the condition is false.
#[derive(Component)]
pub struct ShowIf(pub fn(&Facts) -> bool);

/// Marks a button as the chosen one of a group.
#[derive(Component)]
pub struct ChosenIf(pub fn(&Facts) -> bool);

#[derive(Component)]
pub struct DisabledIf(pub fn(&Facts) -> bool);

/// Shown beside the pointer when it rests on the node.
#[derive(Component)]
pub struct Tip(pub &'static str);

#[derive(Component)]
pub struct ButtonLook {
    pub primary: bool,
    chosen: bool,
}

pub struct StylePlugin;

impl Plugin for StylePlugin {
    fn build(&self, app: &mut App) {
        // The font Bevy itself ships for its widgets. Its default one is monospaced and has few characters.
        load_internal_binary_asset!(app, REGULAR, "../assets/FiraSans-Regular.ttf", load_font);
        load_internal_binary_asset!(app, BOLD, "../assets/FiraSans-Bold.ttf", load_font);
        app.add_systems(Update, (fit_window, live.after(crate::facts::gather), (looks, cards).after(live), focus_ring, tooltip));
    }
}

fn load_font(bytes: &[u8], _: String) -> Font {
    Font::from_bytes(bytes.to_vec())
}

fn font(handle: Handle<Font>, size: f32) -> impl Bundle {
    (TextFont { font: handle.into(), font_size: FontSize::Px(size), ..default() }, LineHeight::RelativeToFont(1.25))
}

/// Text never catches the pointer, so that what it sits on does.
pub fn text(words: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(words), font(REGULAR, size), TextColor(color), Pickable::IGNORE)
}

pub fn bold(words: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(words), font(BOLD, size), TextColor(color), Pickable::IGNORE)
}

pub fn live_text(words: fn(&Facts) -> String, size: f32, color: Color) -> impl Bundle {
    (Live(words), text("", size, color))
}

pub fn live_bold(words: fn(&Facts) -> String, size: f32, color: Color) -> impl Bundle {
    (Live(words), bold("", size, color))
}

pub fn column(gap: f32) -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: px(gap), ..default() }
}

pub fn row(gap: f32) -> Node {
    Node { align_items: AlignItems::Center, column_gap: px(gap), ..default() }
}

pub fn panel(node: Node) -> impl Bundle {
    edged(node, PANEL, EDGE)
}

pub fn edged(node: Node, back: Color, edge: Color) -> impl Bundle {
    let node = Node { border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(10)), ..node };
    (node, BackgroundColor(back), BorderColor::all(edge))
}

/// Room between a panel's edge and what is in it.
pub fn inset(node: Node) -> Node {
    Node { padding: UiRect::axes(px(12), px(10)), ..node }
}

pub fn padded(node: Node) -> impl Bundle {
    panel(inset(node))
}

/// A bar with a rail behind it.
pub fn bar(parent: &mut ChildSpawnerCommands, node: Node, height: f32, color: Color, fill: fn(&Facts) -> f32) {
    let round = BorderRadius::all(px(height / 2.0));
    parent.spawn((Node { height: px(height), border_radius: round, ..node }, BackgroundColor(RAIL), Pickable::IGNORE))
        .with_child((
            Node { height: percent(100), width: percent(0), border_radius: round, ..default() },
            BackgroundColor(color),
            LiveBar(fill),
            Pickable::IGNORE,
        ));
}

/// A button without content. `primary` is for the one thing most people want.
pub fn button(action: Action, primary: bool) -> impl Bundle {
    (
        Node {
            padding: UiRect::axes(px(10), px(5)),
            column_gap: px(6),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(6)),
            ..default()
        },
        Button,
        action,
        ButtonLook { primary, chosen: false },
        Hovered::default(),
        BackgroundColor(if primary { LEAF } else { BUTTON }),
        Outline::new(px(2), px(2), Color::NONE),
    )
}

pub fn text_button<'a>(parent: &'a mut ChildSpawnerCommands, words: impl Into<String>, action: Action, primary: bool) -> EntityCommands<'a> {
    let mut made = parent.spawn(button(action, primary));
    made.with_child(bold(words, BODY, if primary { INK } else { TEXT }));
    made
}

/// A large button for menus, which Tab can reach.
pub fn menu_button<'a>(parent: &'a mut ChildSpawnerCommands, words: impl Into<String>, action: Action, primary: bool) -> EntityCommands<'a> {
    let mut made = parent.spawn((button(action, primary), TabIndex(0)));
    made.entry::<Node>().and_modify(|mut node| {
        node.padding = UiRect::axes(px(20), px(9));
        node.min_width = px(120);
    });
    made.with_child(bold(words, HEAD, if primary { INK } else { TEXT }));
    made
}

/// Keeps every layout made for 1280 by 720 filling the window.
fn fit_window(window: Single<&Window, With<PrimaryWindow>>, mut scale: ResMut<UiScale>) {
    let wanted = (window.height() / 720.0).min(window.width() / 1280.0).max(0.5);
    if (scale.0 - wanted).abs() > 0.001 { scale.0 = wanted }
}

type LiveParts<'a> = (
    Entity,
    Option<&'a Live>,
    Option<&'a mut Text>,
    Option<&'a LiveColor>,
    Option<&'a mut TextColor>,
    Option<&'a mut BackgroundColor>,
    Option<&'a LiveBar>,
    Option<&'a ShowIf>,
    Option<&'a DisabledIf>,
    Has<InteractionDisabled>,
    &'a mut Node,
);

/// Brings everything that follows the game up to date.
pub fn live(
    facts: Res<Facts>,
    mut nodes: Query<LiveParts, Or<(With<Live>, With<LiveColor>, With<LiveBar>, With<ShowIf>, With<DisabledIf>)>>,
    mut commands: Commands,
) {
    for (entity, words, text, color, text_color, back, bar, show, disable, disabled, mut node) in &mut nodes {
        if let (Some(words), Some(mut text)) = (words, text) {
            let now = (words.0)(&facts);
            if text.0 != now { text.0 = now }
        }
        if let Some(color) = color {
            let now = (color.0)(&facts);
            match (text_color, back) {
                (Some(mut text), _) => { text.set_if_neq(TextColor(now)); }
                (_, Some(mut back)) => { back.set_if_neq(BackgroundColor(now)); }
                _ => {}
            }
        }
        if let Some(bar) = bar {
            let width = percent((bar.0)(&facts).clamp(0.0, 1.0) * 100.0);
            if node.width != width { node.width = width }
        }
        if let Some(show) = show {
            let display = if (show.0)(&facts) { Display::Flex } else { Display::None };
            if node.display != display { node.display = display }
        }
        if let Some(disable) = disable {
            let now = (disable.0)(&facts);
            if now && !disabled { commands.entity(entity).insert(InteractionDisabled); }
            if !now && disabled { commands.entity(entity).remove::<InteractionDisabled>(); }
        }
    }
}

type ButtonParts<'a> = (&'a mut ButtonLook, &'a mut BackgroundColor, &'a Hovered, Has<Pressed>, Has<InteractionDisabled>, Option<&'a ChosenIf>, &'a Children);

fn looks(facts: Res<Facts>, mut buttons: Query<ButtonParts>, mut words: Query<&mut TextColor>) {
    for (mut look, mut back, hovered, pressed, disabled, chosen, children) in &mut buttons {
        let chosen = chosen.is_some_and(|c| (c.0)(&facts));
        if look.chosen != chosen { look.chosen = chosen }
        let bright = look.primary || chosen;
        let color = match (disabled, bright) {
            (true, _) => BUTTON_OFF,
            (_, true) if pressed => LEAF.darker(0.08),
            (_, true) if hovered.get() => LEAF.lighter(0.08),
            (_, true) => LEAF,
            _ if pressed => BUTTON_PRESSED,
            _ if hovered.get() => BUTTON_HOVER,
            _ => BUTTON,
        };
        back.set_if_neq(BackgroundColor(color));
        let ink = if disabled { MUTED.with_alpha(0.55) } else if bright { INK } else { TEXT };
        for child in children {
            if let Ok(mut color) = words.get_mut(*child) { color.set_if_neq(TextColor(ink)); }
        }
    }
}

/// Outlines what the keyboard is on.
fn focus_ring(focus: Res<InputFocus>, visible: Res<InputFocusVisible>, mut buttons: Query<(Entity, &mut Outline)>) {
    if !focus.is_changed() && !visible.is_changed() { return }
    for (entity, mut outline) in &mut buttons {
        outline.color = if visible.0 && focus.get() == Some(entity) { TEXT } else { Color::NONE };
    }
}

#[derive(Component)]
struct TipBox;

/// Shows the tip of whatever the pointer has rested on for a moment, kept inside the window.
fn tooltip(
    time: Res<Time<Real>>,
    scale: Res<UiScale>,
    window: Single<&Window, With<PrimaryWindow>>,
    tips: Query<(Entity, &Tip, &Hovered)>,
    boxes: Query<(Entity, &ComputedNode), With<TipBox>>,
    mut nodes: Query<&mut Node, With<TipBox>>,
    mut rested: Local<(Option<Entity>, f32)>,
    mut commands: Commands,
) {
    let over = tips.iter().find(|(_, _, hovered)| hovered.get());
    if over.map(|o| o.0) != rested.0 {
        *rested = (over.map(|o| o.0), 0.0);
        for (entity, _) in &boxes { commands.entity(entity).despawn(); }
        return;
    }
    let (Some((_, tip, _)), Some(pointer)) = (over, window.cursor_position()) else { return };
    let before = rested.1;
    rested.1 += time.delta_secs();
    let pointer = pointer / scale.0;
    if before < 0.4 && rested.1 >= 0.4 {
        // Off screen until its size is known.
        let node = Node { position_type: PositionType::Absolute, left: px(-1000), max_width: px(250), ..default() };
        commands.spawn((edged(inset(node), SOLID, EDGE), TipBox, GlobalZIndex(100), Pickable::IGNORE)).with_child(text(tip.0, SMALL, TEXT));
    }
    for (entity, computed) in &boxes {
        let size = computed.size() * computed.inverse_scale_factor();
        let Ok(mut node) = nodes.get_mut(entity) else { continue };
        if size.x < 1.0 { continue }
        let room = window.size() / scale.0 - size - 8.0;
        node.left = px((pointer.x + 14.0).min(room.x).max(8.0));
        node.top = px(if pointer.y + 20.0 > room.y { pointer.y - size.y - 10.0 } else { pointer.y + 20.0 });
    }
}

/// A large choice on the main menu, with an edge that shows which one is chosen.
#[derive(Component)]
pub struct Card(pub fn(&Facts) -> bool);

fn cards(facts: Res<Facts>, mut cards: Query<(&Card, &Hovered, &mut BorderColor, &mut BackgroundColor)>) {
    for (card, hovered, mut edge, mut back) in &mut cards {
        let chosen = (card.0)(&facts);
        edge.set_if_neq(BorderColor::all(if chosen { LEAF } else if hovered.get() { MUTED } else { EDGE }));
        back.set_if_neq(BackgroundColor(if chosen { PANEL.mix(&LEAF, 0.14) } else { PANEL }));
    }
}
