//! What the player's plant has to spend, and the panel for spending it on the picked node.

use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::{Slider, SliderDragState, SliderRange, SliderThumb, SliderValue, TrackClick},
};
use world::{Amounts, MOST_LEVEL, stage};

use crate::{
    actions::Action,
    facts::{Facts, Offer, Picked},
    style::*,
    words::{self, CURRENCIES, amount},
};

const THUMB: f32 = 13.0;

pub struct GrowthPlugin;

impl Plugin for GrowthPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, place_thumbs);
    }
}

/// One line for each currency: how much there is, and how well the plant's need for it is met.
pub fn wallet(parent: &mut ChildSpawnerCommands) {
    type Line = (fn(&Facts) -> String, fn(&Facts) -> f32, &'static str);
    let lines: [Line; 6] = [
        (|f| owned(f, 0), |f| f.me.light_ok, "Caught by leaves in daylight. Pays for everything, and living parts use some every hour. The bar shows how much light the leaves get."),
        (|f| owned(f, 1), |f| f.me.carbon / (8.0 + f.me.leaf_area * 7.0), "Taken from the air by leaves that have water. New wood and roots are built from it."),
        (|f| owned(f, 2), |f| f.me.water_ok, "Drunk by roots, and lost by leaves in the sun. Branches and upgrades cost some."),
        (|f| owned(f, 3), |f| f.me.nitrogen_ok, "From the soil, most of it in pale green patches. Leaves need a lot of it."),
        (|f| owned(f, 4), |f| f.me.phosphorus_ok, "From the soil, most of it in rusty orange patches. Fruit needs a lot of it."),
        (|f| owned(f, 5), |f| f.me.potassium_ok, "From the soil, most of it in pink patches. Upgrades and fruit need it."),
    ];
    parent.spawn((column(3.0), Pickable::IGNORE)).with_children(|wallet| {
        for (k, (words, fill, tip)) in lines.into_iter().enumerate() {
            let currency = &CURRENCIES[k];
            wallet.spawn((row(7.0), Hovered::default(), Tip(tip))).with_children(|line| {
                line.spawn(dot(currency.color));
                line.spawn((text(currency.name, SMALL, TEXT), Node { width: px(92), ..default() }));
                line.spawn((live_bold(words, BODY, currency.color), Node { width: px(46), ..default() }));
                bar(line, Node { flex_grow: 1.0, ..default() }, 6.0, currency.color, fill);
            });
        }
    });
}

fn owned(f: &Facts, k: usize) -> String {
    amount(k, f.me.stores().to_array()[k])
}

pub fn dot(color: Color) -> impl Bundle {
    (Node { width: px(9), height: px(9), flex_shrink: 0.0, border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(color), Pickable::IGNORE)
}

fn picked(f: &Facts, words: impl Fn(&Picked) -> String) -> String {
    f.picked.as_ref().map(words).unwrap_or_default()
}

/// The picked node: its level, where new growth will go, and what can be bought.
pub fn panel(parent: &mut ChildSpawnerCommands) {
    parent.spawn((padded(column(6.0)), ShowIf(|f| !matches!(f.me.stage, stage::DEAD | stage::SEED)))).with_children(|panel| {
        panel.spawn(live_bold(|f| match &f.picked {
            None => "Grow your plant".into(),
            Some(p) => words::node_title(p.is_root, p.level),
        }, HEAD, TEXT));
        panel.spawn((column(6.0), ShowIf(|f| f.aim.is_some()), Pickable::IGNORE)).with_children(|aim| {
            aim.spawn(live_text(|f| f.aim.map(|a| words::aim_line(a.split, a.chosen, a.most)).unwrap_or_default(), BODY, TEXT));
            aim.spawn(text("Points in a patch glow in its colour. Small red ones cost more than you have.", SMALL, MUTED));
            aim.spawn((Node { flex_wrap: FlexWrap::Wrap, min_height: px(17), ..row(6.0) }, Pickable::IGNORE)).with_children(|line| {
                line.spawn(live_text(|f| if f.aim.is_some_and(|a| a.offer.cost != Amounts::default()) { "Costs" } else { "Point at one to see what it costs" }.into(), SMALL, MUTED));
                for (k, currency) in CURRENCIES.iter().enumerate() { line.spawn((bold("", SMALL, currency.color), AimCost(k))); }
            });
            aim.spawn((Node { column_gap: px(6), ..default() }, Pickable::IGNORE)).with_children(|line| {
                let mut grow = text_button(line, "Grow now", Action::Grow, true);
                grow.insert((Tip("Grows to the points chosen so far (Enter)"), DisabledIf(|f| f.aim.is_none_or(|a| a.chosen == 0)), ShowIf(|f| f.aim.is_some_and(|a| a.split))));
                text_button(line, "Cancel", Action::StopAiming, false).insert(Tip("Back to the node (Esc)"));
            });
        });
        panel.spawn((column(6.0), ShowIf(|f| f.picked.is_none()), Pickable::IGNORE)).with_children(|none| {
            none.spawn(text("Every glowing point on your plant is a node. Click one to make it longer, split it or upgrade it.", SMALL, MUTED));
            text_button(none, "Pick an end of mine", Action::NextEnd, true).insert(Tip("Goes through the ends of your roots, or of your branches when you are above ground (N)"));
        });
        panel.spawn((column(6.0), ShowIf(|f| f.picked.is_some() && f.aim.is_none()), Pickable::IGNORE)).with_children(|some| {
            some.spawn(live_text(|f| picked(f, |p| words::node_line(p.forks, p.level, p.is_root)), SMALL, MUTED));
            some.spawn((row(3.0), Pickable::IGNORE)).with_children(|pips| {
                let lit: [fn(&Facts) -> Color; MOST_LEVEL as usize] = [|f| level_pip(f, 1), |f| level_pip(f, 2), |f| level_pip(f, 3)];
                for color in lit {
                    pips.spawn((
                        Node { flex_grow: 1.0, height: px(5), border_radius: BorderRadius::MAX, ..default() },
                        BackgroundColor(RAIL), LiveColor(color), Pickable::IGNORE,
                    ));
                }
            });
            offer(some, "Extend", Action::Extend, "Grows on from here to a point that you choose (G)", |p| &p.extend);
            offer(some, "Split", Action::Split, "Grows to several points at once, one for each free fork (B)", |p| &p.split);
            offer(some, "Upgrade", Action::Upgrade, "Room for one more fork. A branch carries more leaves, and a root drinks and feeds faster (U)", |p| &p.upgrade);
            some.spawn((Node { column_gap: px(6), ..default() }, Pickable::IGNORE)).with_children(|line| {
                for (words, action, tip) in [
                    ("Next end", Action::NextEnd, "The next end of your plant (N)"),
                    ("Cut off", Action::Cut, "Removes this node and everything beyond it (X)"),
                    ("Let go", Action::Unpick, "Closes this panel"),
                ] {
                    let mut made = text_button(line, words, action, false);
                    made.insert(Tip(tip)).entry::<Node>().and_modify(|mut node| node.flex_grow = 1.0);
                    if action == Action::Cut { made.insert(DisabledIf(|f| f.picked.as_ref().is_none_or(|p| p.is_base))); }
                }
            });
        });
    });
}

fn level_pip(f: &Facts, n: u32) -> Color {
    if f.picked.as_ref().is_some_and(|p| p.level >= n) { SUGAR } else { RAIL }
}

/// The offer that a line of the panel is about. Systems find it through this, because `Live` takes plain functions.
#[derive(Component)]
pub struct OfferCost(fn(&Picked) -> &Offer, usize);

/// One currency in the cost of the points being chosen.
#[derive(Component)]
pub struct AimCost(usize);

/// Says why a move can't be made.
#[derive(Component)]
pub struct OfferReason(fn(&Picked) -> &Offer);

fn offer(parent: &mut ChildSpawnerCommands, name: &str, action: Action, tip: &'static str, which: fn(&Picked) -> &Offer) {
    let off: fn(&Facts) -> bool = match action {
        Action::Extend => |f| f.picked.as_ref().is_none_or(|p| p.extend.refused.is_some()),
        Action::Split => |f| f.picked.as_ref().is_none_or(|p| p.split.refused.is_some()),
        _ => |f| f.picked.as_ref().is_none_or(|p| p.upgrade.refused.is_some()),
    };
    parent.spawn((column(1.0), Pickable::IGNORE)).with_children(|one| {
        one.spawn((row(8.0), Pickable::IGNORE)).with_children(|line| {
            let mut made = text_button(line, name, action, false);
            made.insert((Tip(tip), DisabledIf(off)));
            made.entry::<Node>().and_modify(|mut node| { node.width = px(78); node.flex_shrink = 0.0 });
            line.spawn((Node { flex_wrap: FlexWrap::Wrap, row_gap: px(0), ..row(6.0) }, Pickable::IGNORE)).with_children(|costs| {
                // Further points cost more.
                if action != Action::Upgrade { costs.spawn(text("from", SMALL, MUTED)); }
                for (k, currency) in CURRENCIES.iter().enumerate() { costs.spawn((bold("", SMALL, currency.color), OfferCost(which, k))); }
            });
        });
        one.spawn((text("", 11.0, WARN), OfferReason(which)));
    });
}

/// Fills in the costs, with what is short in red.
pub fn show_offers(
    facts: Res<Facts>,
    mut costs: Query<(&OfferCost, &mut Text, &mut TextColor, &mut Node)>,
    mut aims: Query<(&AimCost, &mut Text, &mut TextColor, &mut Node), Without<OfferCost>>,
    mut reasons: Query<(&OfferReason, &mut Text, &mut Node), (Without<OfferCost>, Without<AimCost>)>,
) {
    let Some(picked) = &facts.picked else { return };
    let have: Amounts = facts.me.stores();
    for (OfferCost(which, k), mut words, mut color, mut node) in &mut costs {
        let cost = which(picked).cost.to_array()[*k];
        node.display = if cost > 0.0 { Display::Flex } else { Display::None };
        let now = format!("{} {}", amount(*k, cost), CURRENCIES[*k].short);
        if words.0 != now { words.0 = now }
        color.set_if_neq(TextColor(if have.to_array()[*k] < cost { DANGER } else { CURRENCIES[*k].color }));
    }
    for (AimCost(k), mut words, mut color, mut node) in &mut aims {
        let cost = facts.aim.map_or(0.0, |a| a.offer.cost.to_array()[*k]);
        node.display = if cost > 0.0 { Display::Flex } else { Display::None };
        let now = format!("{} {}", amount(*k, cost), CURRENCIES[*k].short);
        if words.0 != now { words.0 = now }
        color.set_if_neq(TextColor(if have.to_array()[*k] < cost { DANGER } else { CURRENCIES[*k].color }));
    }
    for (OfferReason(which), mut words, mut node) in &mut reasons {
        let now = which(picked).refused.map(|why| words::refusal(why, picked.is_root)).unwrap_or_default();
        node.display = if now.is_empty() { Display::None } else { Display::Flex };
        if words.0 != now { words.0 = now }
    }
}

/// A slider from 0 to 1. `kind` says what it changes.
pub fn slider(parent: &mut ChildSpawnerCommands, kind: impl Component) {
    parent.spawn((
        Node { flex_grow: 1.0, height: px(THUMB + 3.0), align_items: AlignItems::Center, ..default() },
        kind,
        Slider { track_click: TrackClick::Snap, ..default() },
        SliderValue(0.5),
        SliderRange::new(0.0, 1.0),
        Hovered::default(),
    )).with_children(|slider| {
        slider.spawn((
            Node { width: percent(100), height: px(4), border_radius: BorderRadius::MAX, ..default() },
            BackgroundColor(RAIL),
            Pickable::IGNORE,
        ));
        // Shorter than the slider by one thumb, so that the thumb can be placed in percent.
        slider.spawn((
            Node { position_type: PositionType::Absolute, left: px(0), right: px(THUMB), top: px(1.5), height: px(THUMB), ..default() },
            Pickable::IGNORE,
        )).with_child((
            SliderThumb,
            Node { position_type: PositionType::Absolute, width: px(THUMB), height: px(THUMB), border_radius: BorderRadius::MAX, ..default() },
            BackgroundColor(LEAF),
        ));
    });
}

type Moved = Or<(Changed<SliderValue>, Changed<Hovered>, Changed<SliderDragState>)>;

fn place_thumbs(
    sliders: Query<(Entity, &SliderValue, &SliderRange, &Hovered, &SliderDragState), Moved>,
    children: Query<&Children>,
    mut thumbs: Query<(&mut Node, &mut BackgroundColor), With<SliderThumb>>,
) {
    for (entity, value, range, hovered, drag) in &sliders {
        for child in children.iter_descendants(entity) {
            let Ok((mut node, mut color)) = thumbs.get_mut(child) else { continue };
            node.left = percent(range.thumb_position(value.0) * 100.0);
            color.0 = if hovered.get() || drag.dragging { LEAF.lighter(0.12) } else { LEAF };
        }
    }
}
