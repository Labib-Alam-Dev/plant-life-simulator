//! Every description the player reads that depends on what is happening. All of it is plain functions, with tests.

use world::{Habitat, cause, stage};

use crate::shape::Shape;

/// One growth setting, in the order of `world::Genes`.
pub struct Setting {
    pub name: &'static str,
    pub low: &'static str,
    pub high: &'static str,
    pub tip: &'static str,
}

pub const SETTINGS: [Setting; 8] = [
    Setting { name: "Roots or shoots", low: "More shoots", high: "More roots",
        tip: "How new growth is shared between roots and everything above ground. Roots find water and food. Shoots and leaves make sugar." },
    Setting { name: "Wood or leaves", low: "More wood", high: "More leaves",
        tip: "Wood makes the plant taller and wider. Leaves make sugar, but they lose water." },
    Setting { name: "Root depth", low: "Spread out", high: "Go deep",
        tip: "Whether new roots stay under the surface or head downwards. Which is right depends on where the water is in this soil." },
    Setting { name: "Root forking", low: "Few, long", high: "Many, fine",
        tip: "Many forks search nearby soil thoroughly. Few forks reach new soil sooner." },
    Setting { name: "Crown shape", low: "Wide", high: "Tall",
        tip: "A tall crown climbs out of its neighbours' shade. A wide one catches more light in the open." },
    Setting { name: "Branching", low: "Sparse", high: "Dense",
        tip: "How often a shoot forks. A dense crown has more places for leaves, but it shades itself." },
    Setting { name: "Fruit", low: "Grow first", high: "Fruit first",
        tip: "How much sugar an adult puts into fruit. Fruit carries the seeds you need to win. Young plants don't fruit." },
    Setting { name: "Savings", low: "Spend", high: "Save",
        tip: "How much sugar to keep back for dark days and drought. Saved sugar isn't growing." },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    Light,
    Water,
    Nitrogen,
    Phosphorus,
}

pub const NEEDS: [Need; 4] = [Need::Light, Need::Water, Need::Nitrogen, Need::Phosphorus];

impl Need {
    pub fn name(self) -> &'static str {
        match self {
            Need::Light => "Light",
            Need::Water => "Water",
            Need::Nitrogen => "Nitrogen",
            Need::Phosphorus => "Phosphorus",
        }
    }

    fn remedy(self) -> &'static str {
        match self {
            Need::Light => "It needs leaves in brighter places.",
            Need::Water => "It needs more roots where the soil is wet.",
            Need::Nitrogen | Need::Phosphorus => "It needs more roots in rich soil.",
        }
    }
}

/// The need that holds the plant back most, or none when all are well met. `met` is in the order of `NEEDS`.
pub fn limiting(met: [f32; 4]) -> Option<Need> {
    let (i, &lowest) = met.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1))?;
    (lowest < 0.85).then_some(NEEDS[i])
}

pub fn limiting_text(need: Option<Need>) -> String {
    match need {
        None => "All its needs are met.".into(),
        Some(need) => format!("Held back most by {}. {}", need.name().to_lowercase(), need.remedy()),
    }
}

pub fn stage_name(value: u32) -> &'static str {
    match value {
        stage::SEED => "seed",
        stage::SEEDLING => "seedling",
        stage::SAPLING => "sapling",
        stage::ADULT => "adult",
        stage::DEAD => "dead",
        _ => "gone",
    }
}

pub fn health_word(health: f32) -> &'static str {
    match health {
        h if h > 0.9 => "Healthy",
        h if h > 0.6 => "Weakened",
        h if h > 0.3 => "Struggling",
        h if h > 0.0 => "Dying",
        _ => "Dead",
    }
}

pub fn age(hours: u32) -> String {
    match hours / world::DAY {
        0 => "Under a day old".into(),
        1 => "1 day old".into(),
        days => format!("{days} days old"),
    }
}

pub fn count(n: u32, one: &str, many: &str) -> String {
    match n {
        0 => format!("no {many}"),
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

/// What `generation` means for a plant that isn't the player's.
pub fn generation(n: u32, yours: bool) -> String {
    match (n, yours) {
        (1, true) => "Your child".into(),
        (2, true) => "Your grandchild".into(),
        (_, true) => "Your descendant".into(),
        (0, _) => "One of the first trees here".into(),
        (n, _) => format!("{} generation born here", ordinal(n)),
    }
}

fn ordinal(n: u32) -> String {
    let end = match (n % 10, n % 100) {
        (1, t) if t != 11 => "st",
        (2, t) if t != 12 => "nd",
        (3, t) if t != 13 => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}

/// Where the roots go, and how many there are.
pub fn root_habit(shape: &Shape) -> String {
    if !shape.roots_formed { return "Roots: too young to show a pattern yet.".into() }
    let way = match shape.root_slope {
        s if s > 0.9 => "Roots reach deep down",
        s if s > 0.45 => "Roots go down and outwards about equally",
        _ => "Roots spread wide, close to the surface",
    };
    let share = match shape.root_share {
        s if s > 8.5 => "with a lot of root for its leaves",
        s if s > 2.4 => "with roots and leaves in balance",
        _ => "with little root for its leaves",
    };
    format!("{way}, {share}.")
}

pub fn crown_habit(shape: &Shape) -> String {
    if !shape.crown_formed { return "Crown: too young to show a pattern yet.".into() }
    let form = match shape.crown_slope {
        s if s > 5.0 => "Crown is tall and narrow",
        s if s > 2.8 => "Crown is taller than it is wide",
        _ => "Crown is broad and spreading",
    };
    let cover = if shape.bareness > 5.5 { "with a lot of bare wood" } else { "and full of leaves" };
    format!("{form}, {cover}.")
}

/// One way in which two plants are built differently.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Difference {
    /// Index into `SETTINGS`.
    pub setting: usize,
    /// The other plant has more of it.
    pub more: bool,
    pub much: bool,
    /// How far apart they are, for sorting.
    size: f32,
}

/// Compares how two plants are built, whatever their size. The largest difference comes first.
pub fn compare(you: &Shape, them: &Shape) -> Vec<Difference> {
    let both = |f: fn(&Shape) -> bool| f(you) && f(them);
    let mut found = Vec::new();
    let mut look = |setting, ready, them: f32, you: f32, slack: f32| {
        let size = (them.max(0.01) / you.max(0.01)).ln();
        if ready && size.abs() > slack {
            found.push(Difference { setting, more: size > 0.0, much: size.abs() > 0.7, size: size.abs() });
        }
    };
    let roots = both(|s| s.roots_formed);
    // Every root starts out steep, so past a point steeper says nothing. The offset keeps small slopes from looking far apart.
    let depth = |s: &Shape| s.root_slope.min(1.2) + 0.3;
    look(2, roots, depth(them), depth(you), 0.5);
    look(0, roots, them.root_share, you.root_share, 0.5);
    let crowns = both(|s| s.crown_formed);
    look(4, crowns, them.crown_slope, you.crown_slope, 0.4);
    look(1, crowns || roots, you.bareness, them.bareness, 0.5);
    found.sort_by(|a, b| b.size.total_cmp(&a.size));
    found
}

pub fn difference(d: &Difference) -> String {
    let much = if d.much { "much " } else { "a bit " };
    match (d.setting, d.more) {
        (2, true) => format!("Its roots go {much}deeper than yours for its size."),
        (2, false) => format!("Its roots stay {much}shallower and wider than yours for its size."),
        (0, true) => format!("It has {much}more root for its leaves than you."),
        (0, false) => format!("It has {much}less root for its leaves than you."),
        (4, true) => format!("Its crown is {much}taller and narrower than yours."),
        (4, false) => format!("Its crown is {much}wider than yours for its height."),
        (_, true) => format!("It has {much}more leaves on its wood than you."),
        (_, false) => format!("It has {much}fewer leaves on its wood than you."),
    }
}

/// Which slider moves the player's plant towards the other one, without saying how far.
pub fn nudge(d: &Difference) -> String {
    let s = &SETTINGS[d.setting];
    format!("\"{}\" towards \"{}\"", s.name, if d.more { s.high } else { s.low })
}

/// What the ground is like where a species lives, in one line that hints at its needs.
pub fn habitat(h: Habitat) -> (&'static str, &'static str) {
    match h {
        Habitat::Loam => ("Deep loam", "The topsoil dries out between rains. Steady water lies far below."),
        Habitat::Sand => ("Thin sand over rock", "Rain drains away fast, and hard rock lies just below the surface."),
        Habitat::Peat => ("Wet peat", "Water is close to the surface, and roots in soaked soil suffocate."),
    }
}

/// How the mature trees of a habitat manage, for when none are left to measure.
fn habitat_lesson(h: Habitat) -> &'static str {
    match h {
        Habitat::Loam => "On deep loam, water lies far below. Look at how old trees there reach it.",
        Habitat::Sand => "Rock stops roots going down on sand. Look at how old trees there use the ground beside them.",
        Habitat::Peat => "Deep roots drown in peat. Look at how old trees there keep theirs near the surface.",
    }
}

/// What is about to kill the plant.
#[derive(Clone, Debug, PartialEq)]
pub struct Danger {
    /// Near death, and not just in trouble.
    pub urgent: bool,
    pub title: String,
    pub advice: String,
}

pub struct Vitals {
    pub health: f32,
    /// Health lost in the last hour.
    pub loss: f32,
    pub sugar: f32,
    pub met: [f32; 4],
    pub height: f32,
    pub wind: f32,
    /// Metres of root for each square metre of leaf.
    pub root_share: f32,
}

pub fn danger(v: &Vitals) -> Option<Danger> {
    let dry = v.met[1] < 0.12;
    let starving = v.sugar <= 0.0;
    if v.loss > 0.0 && (dry || starving) {
        let left = (v.health / v.loss).ceil() as u32;
        let time = if left >= 48 { format!("about {} days", left / 24) } else { count(left, "hour", "hours") };
        let (title, advice) = if dry {
            ("Your plant is drying out", "Its roots can't find enough water. Wet soil shows in the water view underground.")
        } else {
            let advice = match limiting(v.met) {
                Some(Need::Light) => "Too little light reaches its leaves to feed it.",
                Some(Need::Water) => "Its leaves lack the water to make sugar.",
                Some(_) => "Without enough nitrogen and phosphorus its leaves work slowly.",
                None => "It uses more sugar than its leaves make. It needs more leaves for its size.",
            };
            ("Your plant is starving", advice)
        };
        return Some(Danger { urgent: v.health < 0.5, title: format!("{title}. It has {time} left."), advice: advice.into() });
    }
    if v.wind > 7.5 && v.height > 2.0 && v.root_share < 4.0 {
        return Some(Danger {
            urgent: false,
            title: "Storm winds can blow your plant over".into(),
            advice: "It is tall and leafy with few roots to hold it. More roots would steady it.".into(),
        });
    }
    if v.health < 0.35 {
        return Some(Danger {
            urgent: false,
            title: "Your plant is weak".into(),
            advice: "It is recovering, but one more bad day could kill it.".into(),
        });
    }
    None
}

pub fn wind(speed: f32) -> &'static str {
    match speed {
        s if s < 2.5 => "Calm",
        s if s < 4.5 => "Light wind",
        s if s < 7.5 => "Windy",
        s if s < 11.0 => "Storm building",
        _ => "Storm",
    }
}

pub fn sky(rain: f32, daylight: f32) -> &'static str {
    match (rain, daylight) {
        (r, _) if r > 0.75 => "Heavy rain",
        (r, _) if r > 0.0 => "Rain",
        (_, d) if d <= 0.0 => "Night",
        (_, d) if d < 0.5 => "Low sun",
        _ => "Sunny",
    }
}

pub fn death(why: u32) -> &'static str {
    match why {
        cause::HUNGER => "It starved. It used more sugar than its leaves could make.",
        cause::THIRST => "It dried out. Its roots couldn't find enough water.",
        cause::WIND => "A storm blew it over. Its roots couldn't hold it.",
        cause::SEED_FAILED => "The seed never sprouted.",
        _ => "It was cut down.",
    }
}

/// How a neighbour died, for the event feed.
pub fn short_death(why: u32) -> &'static str {
    match why {
        cause::HUNGER => "starved",
        cause::THIRST => "died of thirst",
        cause::WIND => "was blown over",
        _ => "died",
    }
}

/// One thing to try next time, from comparing the plant with adults of its kind.
pub fn lesson(you: &Shape, adults: Option<&Shape>, home: Habitat) -> String {
    let found = adults.map(|them| compare(you, them)).unwrap_or_default();
    let Some(d) = found.first() else {
        return if you.roots_formed && adults.is_some() {
            "It was built much like the mature trees of its kind. Try steering its roots to better soil, or keep more sugar saved.".into()
        } else {
            habitat_lesson(home).into()
        };
    };
    let what = match (d.setting, d.more) {
        (2, true) => "roots go deeper",
        (2, false) => "roots stay shallower and spread wider",
        (0, true) => "roots take a bigger share of growth",
        (0, false) => "leaves and shoots take a bigger share of growth",
        (4, true) => "crowns grow taller and narrower",
        (4, false) => "crowns grow wider",
        (_, true) => "branches carry more leaves",
        (_, false) => "wood takes a bigger share than leaves",
    };
    format!("In mature trees of its kind, {what}. Next time, move {}.", nudge(d))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEEP: Shape = Shape { root_slope: 1.5, root_share: 5.0, crown_slope: 3.0, bareness: 3.0, roots_formed: true, crown_formed: true };
    const WIDE: Shape = Shape { root_slope: 0.25, ..DEEP };

    #[test]
    fn the_lowest_need_limits() {
        assert_eq!(limiting([0.9, 0.3, 0.6, 1.0]), Some(Need::Water));
        assert_eq!(limiting([0.4, 0.5, 0.6, 1.0]), Some(Need::Light));
        assert_eq!(limiting([0.9, 0.95, 1.0, 0.88]), None);
        assert!(limiting_text(Some(Need::Phosphorus)).contains("phosphorus"));
    }

    #[test]
    fn root_habits_read_differently() {
        assert!(root_habit(&DEEP).contains("deep"));
        assert!(root_habit(&WIDE).contains("wide"));
        assert!(root_habit(&Shape { root_share: 9.0, ..DEEP }).contains("a lot of root"));
        assert!(root_habit(&Shape { roots_formed: false, ..DEEP }).contains("too young"));
    }

    #[test]
    fn comparison_names_the_largest_difference_first() {
        let you = Shape { root_share: 3.0, ..WIDE };
        let found = compare(&you, &DEEP);
        assert_eq!((found[0].setting, found[0].more, found[0].much), (2, true, true));
        assert_eq!(found[1].setting, 0);
        assert_eq!(difference(&found[0]), "Its roots go much deeper than yours for its size.");
        assert_eq!(nudge(&found[0]), "\"Root depth\" towards \"Go deep\"");
    }

    #[test]
    fn like_plants_and_seedlings_show_no_difference() {
        assert!(compare(&DEEP, &DEEP).is_empty());
        let seedling = Shape { roots_formed: false, crown_formed: false, ..WIDE };
        assert!(compare(&seedling, &DEEP).is_empty());
    }

    #[test]
    fn the_lesson_follows_the_comparison() {
        assert!(lesson(&DEEP, Some(&WIDE), Habitat::Sand).contains("shallower"));
        assert!(lesson(&WIDE, Some(&WIDE), Habitat::Sand).contains("built much like"));
        assert!(lesson(&WIDE, None, Habitat::Sand).contains("Rock"));
    }

    #[test]
    fn danger_names_the_reason_and_the_time_left() {
        let fine = Vitals { health: 1.0, loss: 0.0, sugar: 5.0, met: [1.0; 4], height: 1.0, wind: 3.0, root_share: 5.0 };
        assert_eq!(danger(&fine), None);
        let dry = danger(&Vitals { health: 0.4, loss: 0.01, met: [1.0, 0.0, 1.0, 1.0], ..fine }).unwrap();
        assert!(dry.urgent && dry.title.contains("drying out") && dry.title.contains("40 hours"));
        let shaded = danger(&Vitals { health: 0.8, loss: 0.008, sugar: 0.0, met: [0.2, 1.0, 1.0, 1.0], ..fine }).unwrap();
        assert!(!shaded.urgent && shaded.advice.contains("light"));
        assert!(danger(&Vitals { wind: 12.0, height: 5.0, root_share: 2.0, ..fine }).unwrap().title.contains("Storm"));
    }

    #[test]
    fn counts_and_generations_read_well() {
        assert_eq!(count(0, "child", "children"), "no children");
        assert_eq!(count(1, "child", "children"), "1 child");
        assert_eq!(generation(2, false), "2nd generation born here");
        assert_eq!(generation(1, true), "Your child");
        assert_eq!(ordinal(11), "11th");
    }
}
