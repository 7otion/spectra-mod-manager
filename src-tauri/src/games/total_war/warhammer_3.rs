use super::{FAMILY, SOURCES, TotalWar};
use crate::games::GameInfo;

pub const WARHAMMER_3: TotalWar = TotalWar {
    info: GameInfo {
        app_id: 1142710,
        family: FAMILY,
        series: "Total War",
        title: "Warhammer III",
        name: "Total War: Warhammer III",
        cover: "/tww3.jpg",
        nexus_domain: "totalwarwarhammer3",
        sources: SOURCES,
    },
    mods_folder_name: "warhammer3",
    saves_folder_name: "Warhammer3",
    #[cfg(windows)]
    exe: "Warhammer3.exe",
};
