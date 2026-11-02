use super::{FAMILY, SOURCES, TotalWar};
use crate::games::GameInfo;

pub const WARHAMMER_2: TotalWar = TotalWar {
    info: GameInfo {
        app_id: 594570,
        family: FAMILY,
        series: "Total War",
        title: "Warhammer II",
        name: "Total War: Warhammer II",
        cover: "/tww2.jpg",
        nexus_domain: "totalwarwarhammer2",
        sources: SOURCES,
    },
    mods_folder_name: "warhammer2",
    saves_folder_name: "Warhammer2",
    #[cfg(windows)]
    exe: "Warhammer2.exe",
};
