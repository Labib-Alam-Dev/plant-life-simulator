//! Everything the player can do from a button or a key, and the keys themselves.

use bevy::{
    input_focus::{InputFocus, InputFocusVisible, FocusCause, tab_navigation::{NavAction, TabGroup, TabNavigation, TabNavigationError}},
    prelude::*,
    ui_widgets::Activate,
};
use session::{Auto, Clock, Game, Notice, Overlay, SPEEDS, Screen, View};

use crate::{pages::{Page, Pages}, settings::Settings};

#[derive(Component, Message, Clone, Copy, Debug, PartialEq)]
pub enum Action {
    ChooseSpecies(u32),
    RollSeed,
    NewGame,
    Continue,
    CancelGrowing,
    Quit,

    Open(Page),
    ClosePage,
    Save,
    SaveAndLeave,
    Leave,
    KeepWatching,
    SameForest,
    NewForest,

    Pause,
    Speed(usize),
    /// Lets a computer player make the moves, or stops it.
    Auto,
    Underground,
    Show(Overlay),
    NextOverlay,
    /// Turns the cut through the ground around the plant, by this many steps.
    TurnCut(f32),
    Mute,

    Extend,
    Split,
    Upgrade,
    /// Grows to the points chosen so far.
    Grow,
    /// Stops choosing points.
    StopAiming,
    /// Picks the next end of the player's plant.
    NextEnd,
    Cut,
    ConfirmCut,
    KeepPiece,
    Unpick,

    FindTeacher,
    FlyToInspected,
    FlyHome,
    CloseInspection,

    GuideNext,
    GuideSkip,
}

pub struct ActionsPlugin;

impl Plugin for ActionsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Action>()
            .add_observer(press)
            .add_systems(Update, (keys, apply).chain().in_set(Acting));
    }
}

/// When actions are written and carried out.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Acting;

fn press(pressed: On<Activate>, buttons: Query<&Action>, mut actions: MessageWriter<Action>) {
    if let Ok(action) = buttons.get(pressed.entity) { actions.write(*action); }
}

/// Keys that work while playing, with what the "How to play" page says about them.
pub const PLAY_KEYS: [(KeyCode, Action); 21] = [
    (KeyCode::Space, Action::Pause),
    (KeyCode::Digit1, Action::Speed(0)),
    (KeyCode::Digit2, Action::Speed(1)),
    (KeyCode::Digit3, Action::Speed(2)),
    (KeyCode::Digit4, Action::Speed(3)),
    (KeyCode::Digit5, Action::Speed(4)),
    (KeyCode::Digit6, Action::Speed(5)),
    (KeyCode::KeyT, Action::Auto),
    (KeyCode::BracketLeft, Action::TurnCut(1.0)),
    (KeyCode::BracketRight, Action::TurnCut(-1.0)),
    (KeyCode::Tab, Action::Underground),
    (KeyCode::KeyO, Action::NextOverlay),
    (KeyCode::KeyG, Action::Extend),
    (KeyCode::KeyB, Action::Split),
    (KeyCode::KeyU, Action::Upgrade),
    (KeyCode::Enter, Action::Grow),
    (KeyCode::KeyX, Action::Cut),
    (KeyCode::KeyN, Action::NextEnd),
    (KeyCode::KeyV, Action::FindTeacher),
    (KeyCode::KeyH, Action::Open(Page::HowTo)),
    (KeyCode::Escape, Action::Open(Page::Pause)),
];

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    screen: Res<State<Screen>>,
    pages: Res<Pages>,
    view: Res<View>,
    nav: TabNavigation,
    groups: Query<(Entity, &TabGroup)>,
    mut focus: ResMut<InputFocus>,
    mut focus_visible: ResMut<InputFocusVisible>,
    mut actions: MessageWriter<Action>,
) {
    if keys.just_pressed(KeyCode::KeyM) { actions.write(Action::Mute); }
    if *screen.get() == Screen::Playing && !pages.is_open() {
        for (key, action) in PLAY_KEYS {
            if !keys.just_pressed(key) { continue }
            // Escape first gets out of choosing points.
            actions.write(if key == KeyCode::Escape && view.aim.is_some() { Action::StopAiming } else { action });
        }
        return;
    }
    if keys.just_pressed(KeyCode::Escape) && pages.top().is_some_and(|p| p != Page::End) { actions.write(Action::ClosePage); }
    if keys.just_pressed(KeyCode::Tab) {
        let back = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        if let Some(next) = next_focus(&nav, &groups, &focus, back) {
            focus.set(next, FocusCause::Navigated);
            focus_visible.0 = true;
        }
    }
}

fn next_focus(nav: &TabNavigation, groups: &Query<(Entity, &TabGroup)>, focus: &InputFocus, back: bool) -> Option<Entity> {
    let (step, start) = if back { (NavAction::Previous, NavAction::Last) } else { (NavAction::Next, NavAction::First) };
    let next = nav.navigate(focus, step);
    match next {
        Ok(next) if focus.get().is_some() => Some(next),
        // Nothing has the focus yet, or the window itself does. An open page comes before what lies behind it.
        _ => match groups.iter().find(|(_, group)| group.modal) {
            Some((page, _)) => nav.initialize(page, start).ok(),
            None => match next {
                Ok(next) | Err(TabNavigationError::NoTabGroupForCurrentFocus { new_focus: next, .. }) => Some(next),
                Err(_) => None,
            },
        },
    }
}

/// Carries out the actions about time, view and sound. Other modules do their own.
fn apply(
    mut actions: MessageReader<Action>,
    mut clock: ResMut<Clock>,
    mut auto: ResMut<Auto>,
    mut view: ResMut<View>,
    mut settings: ResMut<Settings>,
    game: Option<Res<Game>>,
    mut notices: MessageWriter<Notice>,
) {
    for action in actions.read() {
        match *action {
            Action::Pause => clock.paused = !clock.paused,
            Action::Speed(speed) if speed < SPEEDS.len() => {
                clock.speed = speed;
                clock.paused = false;
            }
            Action::Auto => if let Some(me) = game.as_ref().and_then(|g| g.world.player()) {
                auto.on = !auto.on;
                notices.write(Notice(if auto.on {
                    let kind = world::species()[me.species as usize].name.to_lowercase();
                    format!("Auto mode is on. Your {kind} now grows the way old {kind} trees do.")
                } else {
                    "Auto mode is off. The moves are yours again.".into()
                }));
            },
            Action::Underground => view.underground = !view.underground,
            Action::Show(overlay) => {
                view.overlay = overlay;
                view.underground = true;
            }
            Action::NextOverlay => {
                // The first press only opens the view, so that nobody misses the plain soil.
                if view.underground {
                    view.overlay = match view.overlay {
                        Overlay::Soil => Overlay::Water,
                        Overlay::Water => Overlay::Nitrogen,
                        Overlay::Nitrogen => Overlay::Phosphorus,
                        Overlay::Phosphorus => Overlay::Potassium,
                        Overlay::Potassium => Overlay::Soil,
                    };
                }
                view.underground = true;
            }
            Action::Mute => settings.muted = !settings.muted,
            _ => {}
        }
    }
}
