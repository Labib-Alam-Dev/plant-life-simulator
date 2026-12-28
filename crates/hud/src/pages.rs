//! Pages that cover the game: the pause menu, "How to play" and the end. The game waits while one is open.

use bevy::{input_focus::{InputFocus, tab_navigation::TabGroup}, prelude::*};
use session::{Clock, Command, Game, Screen};

use crate::{actions::{Acting, Action}, facts::{Facts, Story}, finish, menu};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Pause,
    HowTo,
    End,
}

/// Open pages, with the visible one last.
#[derive(Resource, Default)]
pub struct Pages {
    open: Vec<Page>,
    /// Whether the player had paused the game before the first page opened.
    was_paused: bool,
}

impl Pages {
    pub fn top(&self) -> Option<Page> {
        self.open.last().copied()
    }

    pub fn is_open(&self) -> bool {
        !self.open.is_empty()
    }

    pub fn open(&mut self, page: Page, clock: &mut Clock) {
        if self.open.is_empty() { self.was_paused = clock.paused }
        clock.paused = true;
        self.open.push(page);
    }

    fn close(&mut self, clock: &mut Clock) {
        self.open.pop();
        if self.open.is_empty() { clock.paused = self.was_paused }
    }
}

#[derive(Component)]
struct PageRoot;

pub struct PagesPlugin;

impl Plugin for PagesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pages>()
            .add_systems(OnEnter(Screen::Menu), forget)
            .add_systems(OnEnter(Screen::Growing), forget)
            .add_systems(OnEnter(Screen::Playing), forget)
            .add_systems(Update, (act, show).chain().after(Acting));
    }
}

fn forget(mut pages: ResMut<Pages>) {
    *pages = Pages::default();
}

fn act(
    mut actions: MessageReader<Action>,
    mut pages: ResMut<Pages>,
    mut clock: ResMut<Clock>,
    game: Option<Res<Game>>,
    mut commands: MessageWriter<Command>,
) {
    for action in actions.read() {
        match *action {
            Action::Open(page) => pages.open(page, &mut clock),
            Action::ClosePage => pages.close(&mut clock),
            Action::KeepWatching => {
                pages.open.clear();
                clock.paused = false;
            }
            Action::Save => { commands.write(Command::Save); }
            Action::SaveAndLeave => {
                commands.write(Command::Save);
                commands.write(Command::Leave);
            }
            Action::Leave | Action::CancelGrowing => { commands.write(Command::Leave); }
            Action::SameForest | Action::NewForest => {
                let Some(me) = game.as_ref().and_then(|g| g.world.player()) else { continue };
                let seed = if *action == Action::SameForest { game.as_ref().unwrap().seed } else { menu::random_seed() };
                commands.write(Command::Start { seed, species: me.species });
            }
            _ => {}
        }
    }
}

/// Puts the top page on the screen whenever it changes.
fn show(
    pages: Res<Pages>,
    facts: Res<Facts>,
    story: Res<Story>,
    roots: Query<Entity, With<PageRoot>>,
    mut shown: Local<Option<Page>>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    if pages.top() == *shown { return }
    *shown = pages.top();
    // Focus on something that is gone would swallow keys.
    focus.clear();
    for root in &roots { commands.entity(root).despawn(); }
    let Some(page) = pages.top() else { return };
    commands.spawn((
        PageRoot,
        Node { width: percent(100), height: percent(100), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
        BackgroundColor(Color::srgba(0.02, 0.03, 0.02, 0.6)),
        GlobalZIndex(20),
        TabGroup::modal(),
    )).with_children(|parent| match page {
        Page::Pause => menu::pause_page(parent),
        Page::HowTo => menu::how_to_page(parent),
        Page::End => finish::page(parent, &facts, &story),
    });
}
