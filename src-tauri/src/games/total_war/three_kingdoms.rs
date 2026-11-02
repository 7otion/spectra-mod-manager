use super::{FAMILY, SOURCES, TotalWar};
use crate::games::GameInfo;

pub const THREE_KINGDOMS: TotalWar = TotalWar {
    info: GameInfo {
        app_id: 779340,
        family: FAMILY,
        series: "Total War",
        title: "Three Kingdoms",
        name: "Total War: Three Kingdoms",
        cover: "/tw3k.jpg",
        nexus_domain: "totalwarthreekingdoms",
        sources: SOURCES,
    },
    mods_folder_name: "threekingdoms",
    saves_folder_name: "ThreeKingdoms",
    #[cfg(windows)]
    exe: "Three_Kingdoms.exe",
};
