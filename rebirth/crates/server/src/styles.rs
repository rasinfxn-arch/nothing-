//! Ways to fight for somebody the city has (`bosses`, `patrol`): moves of DCUO that every body built like a person can play. Many of
//! its villains have few or none of their own, and all of them get more.
use crate::cast;
use std::sync::LazyLock;

/// The set that has all of these moves.
pub const SET: &str = "DCHRANIMBA101.CHRANIMBA101_ANIMSET";

/// (for whoever is just near, for the great blows)
pub struct Style(&'static [&'static str], &'static [&'static str]);

pub const BRUTE: usize = 0;
pub const BLASTS: usize = 1;
pub const BLADES: usize = 2;
pub const MARTIAL: usize = 3;
pub const GUNS: usize = 4;
pub const MAGIC: usize = 5;
pub const RINGS: usize = 6;
pub const STAFF: usize = 7;
pub const HAMMER: usize = 8;
/// What the Doomsday of the raid does, by the names of his sounds (`DOSDoomsday_attackHeadStomp01` ...), and more of that kind.
pub const FISTS: usize = 9;
const STYLES: [Style; 10] = [
    Style(&["ATTACKHEADCOMBO01", "ATTACKHEADCOMBO02", "ATTACKHEADCOMBO03", "ATTACKHEADCOMBO04", "ATTACKHEADHEAVY01", "ATTACKGROUNDPOUNDRIGHT01"], &["ATTACKHEADSTOMPANDPUNCH01", "ATTACKHEADSTOMP01", "ATTACKHEADCLAP01", "LIFTSTANDSMASH01", "ATTACKHEADAOE01", "ATTACKHEADCOMBOCHARGELAUNCH04"]),
    Style(&["ATTACKHANDBLASTBASICMELEE01", "ATTACKHANDBLASTBASICMELEE02", "ATTACKHANDBLASTBASICMELEE03", "ATTACKHANDBLASTBASIC01", "ATTACKHANDBLASTBASIC03"], &["ATTACKHANDBLASTFINISHER01", "ATTACKHANDBLASTFINISHER02", "ATTACKHANDBLASTFINISHER05", "ATTACKHANDBLASTFINISHER06", "ATTACKHANDBLASTBASICALT04"]),
    Style(&["ATTACKONEHANDCOMBO01", "ATTACKONEHANDCOMBO02", "ATTACKONEHANDCOMBO03", "ATTACKONEHANDCOMBO04", "ATTACKDUALWIELDHEAVY01"], &["ATTACKONEHANDAOE01", "ATTACKONEHANDHEAVY01", "ATTACKDUALWIELDFLURRYFINISH02", "ATTACKDUALWIELDLUNGEHEAVY01", "ATTACKDUALWIELDAOE01"]),
    Style(&["ATTACKOPENHANDCOMBO01", "ATTACKOPENHANDCOMBO02", "ATTACKOPENHANDCOMBO03", "ATTACKOPENHANDCOMBO04", "ATTACKOPENHANDFINISHERKNEE01"], &["ATTACKOPENHANDAOE01", "ATTACKOPENHANDFINISHERTORNADOKICK01", "ATTACKOPENHANDFINISHERCARTWHEELKICK01", "ATTACKOPENHANDSPINNINGPUNCH01", "ATTACKOPENHANDLUNGEMEDIUM01"]),
    Style(&["ATTACKDUALPISTOLSPECIAL01", "ATTACKDUALPISTOLSPECIAL04", "ATTACKDUALPISTOLSPECIAL05"], &["ATTACKDUALPISTOLAOE01", "ATTACKDUALPISTOLAOE02", "ATTACKDUALPISTOLSPECIAL02", "ATTACKDUALPISTOLSPECIAL06"]),
    Style(&["ATTACKTHROWNPROJECTILE01", "ATTACKTHROWNBASIC01", "ATTACKTHROWNBASIC02"], &["ATTACKCASTSPELL01", "ATTACKENERGYSUMMON", "ATTACKMULTICASTSTART01", "ATTACKWINDMILLCOMBO01", "ATTACKGROUNDPOUNDSTART01"]),
    Style(&["ATTACKRINGHEAVY01", "ATTACKHANDBLASTBASIC02"], &["ATTACKRINGAOE01", "ATTACKRINGINTOENCASETHROWBACK", "ATTACKHANDBLASTFINISHER03"]),
    Style(&["ATTACKSTAFFHEAVYCOMBO01", "ATTACKSTAFFHEAVYCOMBO02", "ATTACKSTAFFLUNGELIGHT01"], &["ATTACKSTAFFAOE01", "ATTACKSTAFFHEAVYCOMBO03", "ATTACKSTAFFHEAVYCOMBO04", "ATTACKSTAFFHEAVYCOMBO05"]),
    Style(&["ATTACKTWOHANDSPECIAL04", "ATTACKTWOHANDSPECIAL08", "ATTACKTWOHANDHEAVY01"], &["ATTACKTWOHANDAOE01", "ATTACKTWOHANDSPECIAL01", "ATTACKTWOHANDSPECIAL03", "ATTACKTWOHANDSPECIAL05"]),
    Style(&["ATTACKHEADCOMBO01", "ATTACKHEADCOMBO02", "ATTACKHEADCOMBO03", "ATTACKHEADCOMBO04", "ATTACKGROUNDPOUNDLEFT01", "ATTACKGROUNDPOUNDRIGHT01"],
        &["ATTACKHEADSTOMP01", "ATTACKHEADCLAP01", "ATTACKHEADCOMBOCHARGELAUNCH01", "ATTACKOPENHANDAOE01", "ATTACKHEADSTOMPANDPUNCH01", "ATTACKHEADCOMBOCHARGELAUNCH03", "LIFTSTANDSMASH01", "ATTACKHEADCOMBOCHARGELAUNCH04"]),
];
/// How it throws somebody, whatever its style.
const THROWS: [&str; 1] = ["LIFTSTANDTHROW01"];

fn numbers(names: &[&str]) -> Vec<u32> {
    names.iter().filter_map(|name| cast::number(name)).collect()
}

static ALL: LazyLock<Vec<(Vec<u32>, Vec<u32>)>> = LazyLock::new(|| STYLES.iter().map(|style| (numbers(style.0), numbers(style.1))).collect());
static THROWN: LazyLock<Vec<u32>> = LazyLock::new(|| numbers(&THROWS));

/// The game's numbers of the moves of some styles: the usual ones, and the great blows.
pub fn hits(styles: &[usize]) -> Vec<u32> {
    styles.iter().flat_map(|style| ALL[*style].0.iter().copied()).collect()
}

pub fn blows(styles: &[usize]) -> Vec<u32> {
    styles.iter().flat_map(|style| ALL[*style].1.iter().copied()).collect()
}

pub fn throws() -> &'static [u32] {
    &THROWN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dcuo_has_every_one_of_these_moves() {
        crate::data::set_folder(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/world"));
        for (n, style) in STYLES.iter().enumerate() {
            assert_eq!((hits(&[n]).len(), blows(&[n]).len()), (style.0.len(), style.1.len()), "style {n}");
        }
        assert!(throws().len() == THROWS.len() && hits(&[BRUTE, MAGIC]).len() == 9);
    }
}
