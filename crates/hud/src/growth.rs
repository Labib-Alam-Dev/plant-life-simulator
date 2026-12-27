//! The eight sliders that decide how the player's plant grows.

use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::{Slider, SliderDragState, SliderRange, SliderThumb, SliderValue, TrackClick, ValueChange},
};
use session::{Game, Screen};
use world::Genes;

use crate::{style::*, words::SETTINGS};

const THUMB: f32 = 13.0;

/// Which setting a slider changes.
#[derive(Component)]
pub struct SettingSlider(pub usize);

pub struct GrowthPlugin;

impl Plugin for GrowthPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(changed)
            .add_systems(Update, (follow.run_if(in_state(Screen::Playing).and_then(resource_exists::<Game>)), place_thumbs).chain());
    }
}

pub fn panel(parent: &mut ChildSpawnerCommands) {
    parent.spawn((padded(column(4.0)), ShowIf(|f| f.me.stage != world::stage::DEAD))).with_children(|panel| {
        panel.spawn(bold("How it grows", HEAD, TEXT));
        for (i, setting) in SETTINGS.iter().enumerate() {
            panel.spawn((column(0.0), Hovered::default(), Tip(setting.tip))).with_children(|one| {
                one.spawn(text(setting.name, SMALL, TEXT));
                one.spawn(row(6.0)).with_children(|line| {
                    let side = |justify| Node { width: px(66), justify_content: justify, ..default() };
                    line.spawn((side(JustifyContent::FlexEnd), Pickable::IGNORE)).with_child(text(setting.low, 11.0, MUTED));
                    slider(line, SettingSlider(i));
                    line.spawn((side(JustifyContent::FlexStart), Pickable::IGNORE)).with_child(text(setting.high, 11.0, MUTED));
                });
            });
        }
    });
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

fn changed(change: On<ValueChange<f32>>, sliders: Query<&SettingSlider>, game: Option<ResMut<Game>>) {
    let (Ok(slider), Some(mut game)) = (sliders.get(change.source), game) else { return };
    let Some(me) = game.world.player_mut() else { return };
    let mut genes = me.genes.to_array();
    genes[slider.0] = change.value;
    me.genes = Genes::from_array(genes);
}

/// Shows what the plant really does, also after loading a game.
fn follow(game: Res<Game>, sliders: Query<(Entity, &SettingSlider, &SliderValue)>, mut commands: Commands) {
    let Some(me) = game.world.player() else { return };
    let genes = me.genes.to_array();
    for (entity, slider, value) in &sliders {
        if value.0 != genes[slider.0] { commands.entity(entity).insert(SliderValue(genes[slider.0])); }
    }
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
