//! Clicking on plants: picking nodes of your own and buying growth for them, and inspecting others.

use bevy::{picking::hover::{HoverMap, Hovered}, picking::PickingSystems, prelude::*, window::PrimaryWindow};
use session::{Game, Notice, Screen, View};
use world::{Move, NONE, World, part};

use crate::{
    actions::{Acting, Action},
    growth,
    link::{self, CameraFocus, Cut, PointerOnPanel, SceneCamera},
    pages::Pages,
    shape, words,
};

/// Cuts that take more than this share of the leaves or roots ask first.
const LARGE_CUT: f32 = 0.15;

#[derive(Resource)]
pub struct Picking {
    /// A large cut waits for a yes.
    pub confirm: bool,
    /// Where new growth goes: away from the node's direction and around it, in radians.
    pub angle: f32,
    pub turn: f32,
}

impl Default for Picking {
    fn default() -> Self {
        Self { confirm: false, angle: 40f32.to_radians(), turn: 0.0 }
    }
}

pub struct PickPlugin;

impl Plugin for PickPlugin {
    fn build(&self, app: &mut App) {
        let playing = in_state(Screen::Playing).and_then(resource_exists::<Game>);
        app.init_resource::<Picking>()
            .add_systems(PreUpdate, watch_pointer.after(PickingSystems::Hover))
            .add_systems(Update, (click, act, plan, point_at_ground).chain().after(Acting).before(crate::facts::gather).run_if(playing));
    }
}

fn watch_pointer(hover: Res<HoverMap>, nodes: Query<(), With<Node>>, mut on_panel: ResMut<PointerOnPanel>) {
    let over = hover.values().any(|hits| hits.keys().any(|&entity| nodes.contains(entity)));
    if on_panel.0 != over { on_panel.0 = over }
}

fn click(
    mouse: Res<ButtonInput<MouseButton>>,
    on_panel: Res<PointerOnPanel>,
    pages: Res<Pages>,
    window: Single<&Window, With<PrimaryWindow>>,
    eye: Single<(&Camera, &GlobalTransform), With<SceneCamera>>,
    game: Res<Game>,
    mut view: ResMut<View>,
    mut picking: ResMut<Picking>,
) {
    if !mouse.just_pressed(MouseButton::Left) || on_panel.0 || pages.is_open() { return }
    let (camera, transform) = *eye;
    let Some(ray) = window.cursor_position().and_then(|at| camera.viewport_to_world(transform, at).ok()) else { return };

    picking.confirm = false;
    let world = &game.world;
    match link::piece_at(&game, ray, view.underground) {
        Some(node) if world.nodes[node].plant == world.env.player => view.picked = Some(node),
        Some(node) => {
            view.picked = None;
            view.inspected = Some(world.nodes[node].plant);
        }
        None => view.picked = None,
    }
}

/// Shows in the scene where the next move would grow: the one whose button is under the mouse, or else the likeliest.
fn plan(game: Res<Game>, picking: Res<Picking>, buttons: Query<(&Action, &Hovered)>, mut view: ResMut<View>) {
    let (angle, turn) = (picking.angle, picking.turn);
    let over = buttons.iter().find(|(action, hovered)| hovered.get() && matches!(action, Action::Extend | Action::Split)).map(|(action, _)| *action);
    let now = view.picked.filter(|&node| node < game.world.live_nodes().len()).and_then(|node| match (over, game.world.free_forks(node)) {
        (_, 0) => None,
        (Some(Action::Extend), _) | (None, 1) => Some(Move::Extend { angle, turn }),
        _ => Some(Move::Split { angle, turn }),
    });
    if view.plan != now { view.plan = now }
}

fn point_at_ground(
    mouse: Res<ButtonInput<MouseButton>>,
    on_panel: Res<PointerOnPanel>,
    pages: Res<Pages>,
    cut: Option<Res<Cut>>,
    window: Single<&Window, With<PrimaryWindow>>,
    eye: Single<(&Camera, &GlobalTransform), With<SceneCamera>>,
    game: Res<Game>,
    mut view: ResMut<View>,
) {
    let busy = on_panel.0 || pages.is_open() || !view.underground || mouse.any_pressed([MouseButton::Right, MouseButton::Middle]);
    let (camera, transform) = *eye;
    let now = cut.filter(|_| !busy).and_then(|cut| {
        let ray = window.cursor_position().and_then(|at| camera.viewport_to_world(transform, at).ok())?;
        link::grid_cell(&game, &cut, ray)
    });
    if view.pointed != now { view.pointed = now }
}

/// The next node of the player's plant that nothing grows out of: a root underground, or else a branch.
fn next_end(world: &World, seen: Option<usize>, underground: bool) -> Option<usize> {
    let kind = if underground { part::ROOT } else { part::SHOOT };
    let nodes = world.live_nodes();
    let mut ends: Vec<bool> = nodes.iter().map(|n| n.plant == world.env.player && n.kind == kind).collect();
    for n in nodes.iter().filter(|n| n.kind != part::REMOVED && n.parent != NONE) { ends[n.parent as usize] = false }
    let from = seen.map_or(0, |i| i + 1);
    (from..ends.len()).chain(0..from).find(|&i| ends[i])
}

fn act(
    mut actions: MessageReader<Action>,
    mut game: ResMut<Game>,
    mut view: ResMut<View>,
    mut picking: ResMut<Picking>,
    mut camera: ResMut<CameraFocus>,
    mut notices: MessageWriter<Notice>,
) {
    for action in actions.read() {
        match *action {
            Action::Extend | Action::Split | Action::Upgrade => match view.picked {
                None => { notices.write(Notice("Click a node of your plant first".into())); }
                Some(node) => {
                    let (angle, turn) = (picking.angle, picking.turn);
                    let what = match action {
                        Action::Extend => Move::Extend { angle, turn },
                        Action::Split => Move::Split { angle, turn },
                        _ => Move::Upgrade,
                    };
                    let old = game.world.env.node_count as usize;
                    let is_root = game.world.nodes[node].kind == part::ROOT;
                    match game.world.order(node, what) {
                        Ok(()) => {
                            // The scene redraws plants when this changes, and the game may be paused.
                            game.revision += 1;
                            if matches!(what, Move::Extend { .. }) { view.picked = Some(old) }
                        }
                        Err(why) => { notices.write(Notice(words::refusal(why, is_root))); }
                    }
                }
            },
            Action::Lean(steps) => picking.angle = (picking.angle + steps as f32 * 10f32.to_radians()).clamp(0.0, growth::WIDEST),
            Action::Turn(steps) => picking.turn = (picking.turn + steps as f32 * 15f32.to_radians()).rem_euclid(std::f32::consts::TAU),
            Action::NextEnd => {
                view.picked = next_end(&game.world, view.picked, view.underground);
                if let Some(n) = view.picked.map(|i| game.world.nodes[i]) {
                    let near = camera.to_distance.min(5.0);
                    camera.fly_to(Vec3::new(n.x, n.y, n.z), near);
                }
            }
            Action::Cut => match view.picked {
                None => { notices.write(Notice("Click a node of your plant first".into())); }
                Some(node) if shape::cut(&game.world, node).share > LARGE_CUT && !picking.confirm => picking.confirm = true,
                Some(node) => cut(&mut game, &mut view, &mut picking, node, &mut notices),
            },
            Action::ConfirmCut => if let Some(node) = view.picked { cut(&mut game, &mut view, &mut picking, node, &mut notices) },
            Action::KeepPiece => picking.confirm = false,
            Action::Unpick => {
                view.picked = None;
                picking.confirm = false;
            }
            Action::FindTeacher => {
                match next_teacher(&game.world, view.inspected) {
                    Some(id) => {
                        view.inspected = Some(id);
                        look_at(&mut camera, &game.world, id);
                    }
                    None => { notices.write(Notice("No mature tree of your kind is alive now".into())); }
                }
            }
            Action::FlyToInspected => if let Some(id) = view.inspected { look_at(&mut camera, &game.world, id) },
            Action::FlyHome => look_at(&mut camera, &game.world, game.world.env.player),
            Action::CloseInspection => view.inspected = None,
            _ => {}
        }
    }
}

fn cut(game: &mut Game, view: &mut View, picking: &mut Picking, node: usize, notices: &mut MessageWriter<Notice>) {
    picking.confirm = false;
    if game.world.prune(node) {
        view.picked = None;
        // The scene redraws plants when this changes, and the game may be paused.
        game.revision += 1;
        notices.write(Notice("Cut off".into()));
    } else {
        notices.write(Notice("The base of the plant can't be cut".into()));
    }
}

/// The closest mature tree of the player's kind, or the one after `seen` when it is one already.
fn next_teacher(world: &World, seen: Option<u32>) -> Option<u32> {
    let me = world.player()?;
    let mut found: Vec<(u32, f32)> = shape::teachers(world, me.species).map(|(id, p)| (id, (p.x - me.x).hypot(p.z - me.z))).collect();
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    let next = found.iter().position(|(id, _)| Some(*id) == seen).map_or(0, |i| (i + 1) % found.len());
    found.get(next).map(|(id, _)| *id)
}

fn look_at(camera: &mut CameraFocus, world: &World, id: u32) {
    let p = &world.plants[id as usize];
    camera.frame_plant(Vec3::new(p.x, p.y, p.z), p.height.max(p.spread * 1.5).max(0.4));
}
