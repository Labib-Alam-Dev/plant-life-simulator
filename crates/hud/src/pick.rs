//! Clicking on plants: picking nodes of your own and buying growth for them, and inspecting others.

use bevy::{picking::hover::HoverMap, picking::PickingSystems, prelude::*, window::PrimaryWindow};
use session::{Aim, Game, Notice, Screen, View};
use world::{Move, NONE, Refusal, World, part};

use crate::{
    actions::{Acting, Action},
    link::{self, CameraFocus, Cut, PointerOnPanel, SceneCamera},
    pages::Pages,
    shape, words,
};

/// Cuts that take more than this share of the leaves or roots ask first.
const LARGE_CUT: f32 = 0.15;
/// Radians that one press turns the cut through the ground.
const TURN: f32 = std::f32::consts::PI / 8.0;

#[derive(Resource, Default)]
pub struct Picking {
    /// A large cut waits for a yes.
    pub confirm: bool,
    /// The picked node is the start of new growth, and the pick goes along with it to its end.
    following: bool,
}

pub struct PickPlugin;

impl Plugin for PickPlugin {
    fn build(&self, app: &mut App) {
        let playing = in_state(Screen::Playing).and_then(resource_exists::<Game>);
        app.init_resource::<Picking>()
            .add_systems(PreUpdate, watch_pointer.after(PickingSystems::Hover))
            .add_systems(Update, (click, act, follow_growth, aim, point_at_ground).chain().after(Acting).before(crate::facts::gather).run_if(playing));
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
    mut actions: MessageWriter<Action>,
) {
    if !mouse.just_pressed(MouseButton::Left) || on_panel.0 || pages.is_open() { return }
    let (camera, transform) = *eye;
    let Some(ray) = window.cursor_position().and_then(|at| camera.viewport_to_world(transform, at).ok()) else { return };

    (picking.confirm, picking.following) = (false, false);
    let world = &game.world;
    if let Some(aim) = &mut view.aim {
        if let Some(cell) = link::nearest_cell(&game, ray, aim.points.iter().map(|p| p.0)) {
            match aim.chosen.iter().position(|&c| c == cell) {
                Some(again) => { aim.chosen.remove(again); }
                None => aim.chosen.push(cell),
            }
            aim.version += 1;
            let most = if aim.split { view.picked.map_or(0, |node| world.free_forks(node) as usize) } else { 1 };
            if view.aim.as_ref().is_some_and(|aim| aim.chosen.len() >= most) { actions.write(Action::Grow); }
            return;
        }
        // A click beside the points changes nothing, unless it is on another node of the plant.
        match link::piece_at(&game, ray, view.underground) {
            Some(node) if world.nodes[node].plant == world.env.player && view.picked != Some(node) => view.aim = None,
            _ => return,
        }
    }
    match link::piece_at(&game, ray, view.underground) {
        Some(node) if world.nodes[node].plant == world.env.player => view.picked = Some(node),
        Some(node) => {
            view.picked = None;
            view.inspected = Some(world.nodes[node].plant);
        }
        None => view.picked = None,
    }
}

/// Keeps the points that can be chosen up to date, and shows the way to the chosen ones and the one under the mouse.
fn aim(
    on_panel: Res<PointerOnPanel>,
    pages: Res<Pages>,
    window: Single<&Window, With<PrimaryWindow>>,
    eye: Single<(&Camera, &GlobalTransform), With<SceneCamera>>,
    game: Res<Game>,
    mut view: ResMut<View>,
) {
    let world = &game.world;
    let node = view.picked.filter(|&node| node < world.live_nodes().len() && world.free_forks(node) > 0);
    let (Some(node), Some(mut now)) = (node, view.aim.clone()) else {
        if view.aim.is_some() || view.plan.is_some() { (view.aim, view.plan) = (None, None) }
        return;
    };
    let near = world.reachable(node);
    now.chosen.retain(|cell| near.contains(cell));
    let have = world.player().map(|p| p.stores()).unwrap_or_default();
    let most = if now.split { world.free_forks(node) as usize } else { 1 };
    let with = |chosen: &[usize], cell: usize| Move::reach(chosen.iter().copied().filter(|&c| c != cell).take(most - 1).chain([cell]));
    now.points = near.iter().map(|&cell| (cell, have.lacks(world.cost(node, with(&now.chosen, cell))).is_none())).collect();
    let (camera, transform) = *eye;
    let ray = window.cursor_position().filter(|_| !on_panel.0 && !pages.is_open()).and_then(|at| camera.viewport_to_world(transform, at).ok());
    now.over = ray.and_then(|ray| link::nearest_cell(&game, ray, near.into_iter()));
    if view.aim.as_ref().is_some_and(|old| old.points != now.points || old.chosen != now.chosen) { now.version += 1 }
    let plan = match now.over {
        Some(cell) => Some(with(&now.chosen, cell)),
        None => (!now.chosen.is_empty()).then(|| Move::reach(now.chosen.iter().copied())),
    };
    if view.plan != plan { view.plan = plan }
    if view.aim.as_ref() != Some(&now) { view.aim = Some(now) }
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
    if let Some(aim) = &view.aim {
        // The box tells about the point that would be chosen.
        let now = aim.over.filter(|_| view.underground && !busy);
        if view.pointed != now { view.pointed = now }
        return;
    }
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
            Action::Extend | Action::Split => match view.picked {
                None => { notices.write(Notice("Click a node of your plant first".into())); }
                Some(node) => {
                    let n = game.world.nodes[node];
                    let is_root = n.kind == part::ROOT;
                    let split = *action == Action::Split;
                    if split && game.world.free_forks(node) == 1 && game.world.arms_of(node) == 0 {
                        notices.write(Notice(words::refusal(Refusal::Full, is_root)));
                        continue;
                    }
                    // The nearest point tells whether anything can grow here at all.
                    let nearest = game.world.reachable(node).into_iter().take(1);
                    match game.world.check(node, Move::reach(nearest)) {
                        Err(why) => { notices.write(Notice(words::refusal(why, is_root))); }
                        Ok(_) => {
                            view.aim = Some(Aim { split, ..default() });
                            if is_root { view.underground = true }
                            let near = camera.to_distance.min(5.0);
                            fly_to_node(&mut camera, &game.world, node, near);
                        }
                    }
                }
            },
            Action::Upgrade => match view.picked {
                None => { notices.write(Notice("Click a node of your plant first".into())); }
                Some(node) => buy(&mut game, node, Move::Upgrade, &mut notices),
            },
            Action::Grow => if let Some((aim, node)) = view.aim.clone().zip(view.picked) && !aim.chosen.is_empty() {
                let old = game.world.env.node_count as usize;
                buy(&mut game, node, Move::reach(aim.chosen.iter().copied()), &mut notices);
                if game.world.env.node_count as usize > old {
                    view.aim = None;
                    if !aim.split { (view.picked, picking.following) = (Some(old), true) }
                } else if let Some(aim) = &mut view.aim {
                    // It couldn't be paid for, so the last point is free to choose again.
                    aim.chosen.pop();
                    aim.version += 1;
                }
            },
            Action::StopAiming => view.aim = None,
            Action::Underground => {
                // Roots can't be aimed from above.
                if !view.underground && view.picked.is_some_and(|i| game.world.nodes[i].kind == part::ROOT) { view.aim = None }
            }
            Action::NextEnd => {
                (view.aim, picking.following) = (None, false);
                view.picked = next_end(&game.world, view.picked, view.underground);
                if let Some(node) = view.picked {
                    let near = camera.to_distance.min(4.0);
                    fly_to_node(&mut camera, &game.world, node, near);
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
                view.aim = None;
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
            Action::TurnCut(steps) => camera.turn_cut(steps * TURN),
            Action::FlyToInspected => if let Some(id) = view.inspected { look_at(&mut camera, &game.world, id) },
            Action::FlyHome => look_at(&mut camera, &game.world, game.world.env.player),
            Action::CloseInspection => view.inspected = None,
            _ => {}
        }
    }
}

/// New growth comes piece by piece. This keeps its last piece picked, so that the player can go on from its end.
fn follow_growth(game: Res<Game>, mut picking: ResMut<Picking>, mut view: ResMut<View>) {
    if !picking.following { return }
    let nodes = game.world.live_nodes();
    let Some(mut at) = view.picked.filter(|&i| i < nodes.len()) else {
        picking.following = false;
        return;
    };
    while let Some(next) = (at + 1..nodes.len()).find(|&i| nodes[i].parent as usize == at && nodes[i].kind != part::REMOVED) { at = next }
    if view.picked != Some(at) { view.picked = Some(at) }
    if nodes[at].saved < 1.0 { picking.following = false }
}

fn buy(game: &mut Game, node: usize, what: Move, notices: &mut MessageWriter<Notice>) {
    let is_root = game.world.nodes[node].kind == part::ROOT;
    match game.world.order(node, what) {
        // The scene redraws plants when this changes, and the game may be paused.
        Ok(()) => game.revision += 1,
        Err(why) => { notices.write(Notice(words::refusal(why, is_root))); }
    }
}

fn cut(game: &mut Game, view: &mut View, picking: &mut Picking, node: usize, notices: &mut MessageWriter<Notice>) {
    picking.confirm = false;
    if game.world.prune(node) {
        (view.picked, view.aim) = (None, None);
        // The scene redraws plants when this changes, and the game may be paused.
        game.revision += 1;
        notices.write(Notice("Cut off".into()));
    } else {
        notices.write(Notice("The base of the plant can't be cut".into()));
    }
}

/// Roots are shown on the cut through the ground, turned to run through them.
fn fly_to_node(camera: &mut CameraFocus, world: &World, node: usize, distance: f32) {
    let n = &world.nodes[node];
    let at = Vec3::new(n.x, n.y, n.z);
    if n.kind == part::ROOT {
        let p = &world.plants[n.plant as usize];
        camera.show_root(Vec3::new(p.x, p.y, p.z), at, distance);
    } else {
        camera.fly_to(at, distance);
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
