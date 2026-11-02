use std::collections::HashMap;
use std::fs;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock};

#[cfg(windows)]
use pelite::FileMap;
#[cfg(windows)]
use pelite::pe64::{Pe, PeFile};
use rpfm_lib::files::pack::Pack;
use rpfm_lib::files::table::DecodedData;
use rpfm_lib::files::{
    Container, ContainerPath, DecodeableExtraData, FileType, RFile, RFileDecoded,
};
use rpfm_lib::games::GameInfo as RpfmGameInfo;
use rpfm_lib::schema::{Definition, FieldType, Schema};

use super::{
    Candidate, ConflictRules, DecodedFragment, Editor, Fact, GameInfo, GameSupport, InstallInputs,
    Installable, LaunchMod, ModContents, ModInfo, ModProblem, ModSource, RequiredMod, SaveDetails,
    SaveReading, SchemaSource, Selection, SourceEntry,
};
use crate::conflicts::hash_bytes;
use crate::error::AppError;
use crate::load_order::{self, SortItem};
use crate::paths::{extension_of, file_name_of, file_name_string, has_extension, stem_of};
#[cfg(windows)]
use crate::process::spawn_detached;
use crate::time::unix_seconds;

mod conflict_rules;
mod saves;
mod three_kingdoms;
mod warhammer_2;
mod warhammer_3;

pub use three_kingdoms::THREE_KINGDOMS;
pub use warhammer_2::WARHAMMER_2;
pub use warhammer_3::WARHAMMER_3;

const FAMILY: &str = "total_war";
const SOURCES: &[ModSource] = &[ModSource::Workshop, ModSource::Nexus, ModSource::Local];
const IMAGE_EXTENSIONS: [&str; 3] = ["png", "jpg", "jpeg"];
const IGNORED_STEAM_TAGS: [&str; 1] = ["mod"];
const PACK_EXTENSION: &str = "pack";
const CONFLICT_IGNORED_FILES: [&str; 5] = [
    "version.txt",
    "update.txt",
    "changelog.txt",
    "whmm_update.txt",
    ".gitignore",
];
const CONFLICT_IGNORED_FOLDER: &str = ".git/";
const RECORD_FOLDER: &str = "db/";
const LOC_EXTENSION: &str = ".loc";
const LOC_TABLE: &str = "loc";
const SCHEMA_SOURCE: &str = "https://raw.githubusercontent.com/Frodo45127/rpfm-schemas/master/";
const INSTALL_INPUTS: InstallInputs = InstallInputs {
    extensions: &[PACK_EXTENSION],
    folders: false,
};
const PATCH_SUFFIX: &str = "_patch";
const LAUNCH_LIST: &str = "spectra_mod_manager_used_mods.txt";
const SAVES_ROOT: &str = "The Creative Assembly";
const SAVES_FOLDER: &str = "save_games";
const SAVE_EXTENSION: &str = "save";
const RPFM: Editor = Editor {
    id: "rpfm",
    name: "RPFM",
};
const NO_PACK_FILE: &str = "no_pack_file";
const MANY_PACK_FILES: &str = "many_pack_files";

type SchemaCache = Mutex<HashMap<PathBuf, (u64, Option<Arc<Schema>>)>>;

pub struct TotalWar {
    info: GameInfo,
    mods_folder_name: &'static str,
    saves_folder_name: &'static str,
    #[cfg(windows)]
    exe: &'static str,
}

struct FolderContents {
    folder_name: String,
    pack_files: Vec<PathBuf>,
    image_files: Vec<PathBuf>,
    size_bytes: u64,
}

struct FragmentDecoder {
    game: Arc<RpfmGameInfo>,
    schema: Option<Arc<Schema>>,
}

impl GameSupport for TotalWar {
    fn info(&self) -> GameInfo {
        self.info
    }

    fn conflict_rules(&self) -> &'static dyn ConflictRules {
        &conflict_rules::RULES
    }

    fn mods_folder_name(&self) -> &'static str {
        self.mods_folder_name
    }

    fn install_inputs(&self) -> InstallInputs {
        INSTALL_INPUTS
    }

    fn find_installable(&self, entries: &[SourceEntry]) -> Installable {
        let mut packs: Vec<&SourceEntry> = entries
            .iter()
            .filter(|entry| has_extension(&entry.path, PACK_EXTENSION))
            .collect();
        packs.sort_by(|a, b| b.size.cmp(&a.size));
        let candidates = packs
            .iter()
            .enumerate()
            .map(|(index, pack)| {
                let file_name = file_name_of(&pack.path);
                let stem = stem_of(file_name);
                let role = if stem.to_ascii_lowercase().ends_with(PATCH_SUFFIX) {
                    "patch"
                } else if index == 0 {
                    "main"
                } else {
                    "alternative"
                };
                let mut candidate_entries = vec![pack.path.clone()];
                if let Some(image) = companion_image(entries, stem) {
                    candidate_entries.push(image.path.clone());
                }
                Candidate {
                    id: pack.path.clone(),
                    name: stem.to_owned(),
                    identity: Fact {
                        label: "identifiedBy",
                        value: file_name.to_owned(),
                    },
                    facts: vec![Fact {
                        label: "role",
                        value: role.to_owned(),
                    }],
                    size_bytes: pack.size,
                    entries: candidate_entries,
                    problem: None,
                }
            })
            .collect();
        Installable {
            candidates,
            selection: Selection::Single,
            identities_can_coexist: false,
        }
    }

    fn nothing_installable_key(&self) -> &'static str {
        "library.installMod.nothing.totalWar"
    }

    #[cfg(windows)]
    fn holds_game(&self, path: &Path) -> bool {
        path.join(self.exe).is_file()
    }

    #[cfg(not(windows))]
    fn holds_game(&self, _path: &Path) -> bool {
        unimplemented!("checking a game folder on this platform")
    }

    fn mod_info(&self, folder: &Path) -> Result<ModInfo, AppError> {
        Ok(FolderContents::read(folder)?.into_mod_info())
    }

    fn index_mod(&self, folder: &Path, schema: Option<&Path>) -> Result<ModContents, AppError> {
        let mut pack = self.open_pack(folder)?;
        let dependencies = pack
            .dependencies()
            .iter()
            .filter(|(is_hard, _)| *is_hard)
            .map(|(_, name)| RequiredMod {
                game_file: name.clone(),
                title: pack_title(name).to_owned(),
            })
            .collect();
        let mut files: Vec<String> = pack
            .paths_raw()
            .into_iter()
            .map(|path| path.to_lowercase())
            .filter(|path| !is_ignored_for_conflicts(path))
            .collect();
        files.sort();
        files.dedup();
        let fragments = self.decode_pack(&mut pack, schema)?;
        Ok(ModContents {
            files,
            dependencies,
            fragments,
        })
    }

    fn decode_records(
        &self,
        folder: &Path,
        schema: Option<&Path>,
    ) -> Result<Vec<DecodedFragment>, AppError> {
        let mut pack = self.open_pack(folder)?;
        self.decode_pack(&mut pack, schema)
    }

    fn decode_fragment(
        &self,
        folder: &Path,
        path: &str,
        schema: Option<&Path>,
    ) -> Result<Option<DecodedFragment>, AppError> {
        let mut pack = self.open_pack(folder)?;
        let decoder = FragmentDecoder::new(self.info.app_id, schema)?;
        let extra = decoder.extra();
        Ok(pack
            .file_mut(path, true)
            .and_then(|file| decoder.decode(file, &extra)))
    }

    fn schema_source(&self) -> Option<SchemaSource> {
        rpfm_game(self.info.app_id).ok().map(|game| {
            let file = game.schema_file_name().clone();
            SchemaSource {
                url: format!("{SCHEMA_SOURCE}{file}"),
                file,
            }
        })
    }

    fn validate_schema(&self, path: &Path) -> Result<usize, AppError> {
        Schema::load(path, None)
            .map(|schema| schema.definitions().len())
            .map_err(|error| AppError::Custom(error.to_string()))
    }

    fn hash_mod_files(
        &self,
        folder: &Path,
        paths: &[String],
    ) -> Result<HashMap<String, u64>, AppError> {
        let mut pack = self.open_pack(folder)?;
        let mut hashes = HashMap::new();
        for path in paths {
            let Some(file) = pack.file_mut(path, true) else {
                continue;
            };
            let stored = file.path_in_container_raw().to_owned();
            if let Ok(data) = file.load().and_then(|()| file.cached()) {
                hashes.insert(path.clone(), hash_bytes(data));
            }
            pack.remove(&ContainerPath::File(stored));
        }
        Ok(hashes)
    }

    fn local_source_ref(&self, folder_name: &str) -> String {
        format!("{folder_name}.{PACK_EXTENSION}")
    }

    fn ignored_steam_tags(&self) -> &'static [&'static str] {
        &IGNORED_STEAM_TAGS
    }

    #[cfg(windows)]
    fn process_name(&self) -> &'static str {
        self.exe
    }

    #[cfg(not(windows))]
    fn process_name(&self) -> &'static str {
        unimplemented!("naming the game process on this platform")
    }

    fn saves_folder(&self, roaming: &Path) -> PathBuf {
        roaming
            .join(SAVES_ROOT)
            .join(self.saves_folder_name)
            .join(SAVES_FOLDER)
    }

    fn save_extension(&self) -> &'static str {
        SAVE_EXTENSION
    }

    fn read_saves(
        &self,
        reading: &SaveReading,
        saves: &[PathBuf],
    ) -> Vec<Result<SaveDetails, AppError>> {
        self.read_save_batch(reading, saves)
    }

    fn read_save_slow_extra(
        &self,
        reading: &SaveReading,
        save: &Path,
    ) -> Result<serde_json::Value, AppError> {
        self.read_slow_extra(reading, save)
    }

    #[cfg(windows)]
    fn installed_version(&self, install_path: &Path) -> Option<String> {
        let map = FileMap::open(&install_path.join(self.exe)).ok()?;
        let file = PeFile::from_bytes(&map).ok()?;
        let version = file.resources().ok()?.version_info().ok()?;
        let number = version.fixed()?.dwFileVersion;
        Some(format!(
            "{}.{}.{}",
            number.Major, number.Minor, number.Patch
        ))
    }

    #[cfg(not(windows))]
    fn installed_version(&self, _install_path: &Path) -> Option<String> {
        unimplemented!("reading the game version on this platform")
    }

    fn sort_order(&self, items: &[SortItem]) -> Vec<SortItem> {
        load_order::respect_requirements(load_order::alphabetical(items))
    }

    #[cfg(windows)]
    fn launch(
        &self,
        install_path: &Path,
        mods: &[LaunchMod],
        save: Option<&str>,
    ) -> Result<(), AppError> {
        fs::write(install_path.join(LAUNCH_LIST), TotalWar::launch_list(mods))?;
        let mut command = Command::new(install_path.join(self.exe));
        command
            .current_dir(install_path)
            .raw_arg(format!("{LAUNCH_LIST};"));
        if let Some(save) = save {
            command.raw_arg(format!("game_startup_mode campaign_load \"{save}\";"));
        }
        spawn_detached(&mut command)
    }

    #[cfg(not(windows))]
    fn launch(
        &self,
        _install_path: &Path,
        _mods: &[LaunchMod],
        _save: Option<&str>,
    ) -> Result<(), AppError> {
        unimplemented!("launching the game on this platform")
    }

    fn editor(&self) -> Option<Editor> {
        Some(RPFM)
    }

    fn editor_file(&self, folder: &Path) -> Result<PathBuf, AppError> {
        Self::single_pack(folder)
    }
}

impl TotalWar {
    fn decode_pack(
        &self,
        pack: &mut Pack,
        schema: Option<&Path>,
    ) -> Result<Vec<DecodedFragment>, AppError> {
        let decoder = FragmentDecoder::new(self.info.app_id, schema)?;
        let extra = decoder.extra();
        Ok(pack
            .files_by_type_mut(decoder.file_types())
            .into_iter()
            .filter_map(|file| decoder.decode(file, &extra))
            .collect())
    }

    fn open_pack(&self, folder: &Path) -> Result<Pack, AppError> {
        let pack = Self::single_pack(folder)?;
        let game = rpfm_game(self.info.app_id)?;
        Pack::read_and_merge(&[pack], &game, true, false, false)
            .map_err(|error| AppError::Custom(error.to_string()))
    }

    fn single_pack(folder: &Path) -> Result<PathBuf, AppError> {
        let contents = FolderContents::read(folder)?;
        let [pack] = contents.pack_files.as_slice() else {
            return Err(AppError::Custom(format!(
                "{} holds no single pack file",
                folder.display()
            )));
        };
        Ok(pack.clone())
    }

    fn launch_list(mods: &[LaunchMod]) -> String {
        let mut folders: Vec<String> = Vec::new();
        for item in mods {
            let folder = item.folder.to_string_lossy().replace('\\', "/");
            if !folders.contains(&folder) {
                folders.push(folder);
            }
        }
        let directories = folders
            .iter()
            .map(|folder| format!("add_working_directory \"{folder}\";\n"));
        let lines = mods
            .iter()
            .rev()
            .flat_map(|item| item.game_files.iter().rev())
            .map(|game_file| format!("mod \"{game_file}\";\n"));
        directories.chain(lines).collect()
    }
}

impl FragmentDecoder {
    fn new(app_id: u32, schema: Option<&Path>) -> Result<Self, AppError> {
        Ok(Self {
            game: rpfm_game(app_id)?,
            schema: schema.and_then(load_schema),
        })
    }

    fn file_types(&self) -> &'static [FileType] {
        if self.schema.is_some() {
            &[FileType::DB, FileType::Loc]
        } else {
            &[FileType::Loc]
        }
    }

    fn extra(&self) -> Option<DecodeableExtraData<'_>> {
        let mut extra = DecodeableExtraData::default();
        extra.set_game_info(Some(&self.game));
        extra.set_schema(self.schema.as_deref());
        Some(extra)
    }

    fn decode(
        &self,
        file: &mut RFile,
        extra: &Option<DecodeableExtraData>,
    ) -> Option<DecodedFragment> {
        if !self.file_types().contains(&file.file_type()) {
            return None;
        }
        let path = file.path_in_container_raw().to_lowercase();
        match file.decode(extra, false, true) {
            Ok(Some(RFileDecoded::DB(db))) => Some(decoded_fragment(
                path,
                db.table_name().to_lowercase(),
                db.definition(),
                &db.definition().key_column_positions(),
                &db.data(),
            )),
            Ok(Some(RFileDecoded::Loc(loc))) => Some(decoded_fragment(
                path,
                LOC_TABLE.to_owned(),
                loc.definition(),
                &[0],
                &loc.data(),
            )),
            _ => None,
        }
    }
}

fn load_schema(path: &Path) -> Option<Arc<Schema>> {
    static SCHEMAS: OnceLock<SchemaCache> = OnceLock::new();
    let modified = fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(unix_seconds)
        .unwrap_or_default();
    let Ok(mut schemas) = SCHEMAS.get_or_init(Default::default).lock() else {
        tracing::warn!("schema lock poisoned, decoding loc only");
        return None;
    };
    if let Some((_, schema)) = schemas.get(path).filter(|(stamp, _)| *stamp == modified) {
        return schema.clone();
    }
    let schema = match Schema::load(path, None) {
        Ok(schema) => Some(Arc::new(schema)),
        Err(error) => {
            tracing::warn!(path = %path.display(), %error, "schema not loaded, decoding loc only");
            None
        }
    };
    schemas.insert(path.to_path_buf(), (modified, schema.clone()));
    schema
}

fn decoded_fragment(
    path: String,
    table: String,
    definition: &Definition,
    key_columns: &[usize],
    rows: &[Vec<DecodedData>],
) -> DecodedFragment {
    let patches = Some(definition.patches());
    let fields = definition.fields_processed();
    let filename_fields: Vec<(usize, Vec<String>)> = fields
        .iter()
        .enumerate()
        .filter(|(_, field)| field.is_filename(patches))
        .map(|(index, field)| {
            (
                index,
                field
                    .filename_relative_path(patches)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|pattern| pattern.trim().to_lowercase())
                    .filter(|pattern| !pattern.is_empty())
                    .collect(),
            )
        })
        .collect();
    let rows: Vec<Vec<String>> = rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|cell| cell.data_to_string().into_owned())
                .collect()
        })
        .collect();
    let refs = rows
        .iter()
        .map(|row| {
            let mut refs = Vec::new();
            for (index, patterns) in &filename_fields {
                let Some(value) = row.get(*index) else {
                    continue;
                };
                let value = value.trim().replace('\\', "/").to_lowercase();
                if value.is_empty() {
                    continue;
                }
                if patterns.is_empty() {
                    refs.push(value.clone());
                }
                for pattern in patterns {
                    refs.push(if pattern.contains('%') {
                        pattern.replace('%', &value)
                    } else {
                        value.clone()
                    });
                }
            }
            refs.sort();
            refs.dedup();
            refs
        })
        .collect();
    DecodedFragment {
        path,
        table,
        columns: fields.iter().map(|field| field.name().to_owned()).collect(),
        defaults: fields
            .iter()
            .map(|field| field.default_value(patches))
            .collect(),
        numeric: fields
            .iter()
            .map(|field| is_numeric(field.field_type()))
            .collect(),
        key_columns: key_columns.to_vec(),
        rows,
        refs,
    }
}

fn is_numeric(field_type: &FieldType) -> bool {
    matches!(
        field_type,
        FieldType::F32
            | FieldType::F64
            | FieldType::I16
            | FieldType::I32
            | FieldType::I64
            | FieldType::OptionalI16
            | FieldType::OptionalI32
            | FieldType::OptionalI64
    )
}

fn pack_title(file_name: &str) -> &str {
    if has_extension(file_name, PACK_EXTENSION) {
        stem_of(file_name)
    } else {
        file_name
    }
}

fn rpfm_game(app_id: u32) -> Result<Arc<RpfmGameInfo>, AppError> {
    static GAMES: OnceLock<Mutex<HashMap<u32, Arc<RpfmGameInfo>>>> = OnceLock::new();
    let mut games = GAMES
        .get_or_init(Default::default)
        .lock()
        .map_err(|_| AppError::Custom("rpfm game lock poisoned".to_owned()))?;
    if let Some(game) = games.get(&app_id) {
        return Ok(game.clone());
    }
    let game = Arc::new(
        RpfmGameInfo::game_by_steam_id(u64::from(app_id))
            .map_err(|error| AppError::Custom(error.to_string()))?,
    );
    games.insert(app_id, game.clone());
    Ok(game)
}

fn is_ignored_for_conflicts(path: &str) -> bool {
    path.starts_with(RECORD_FOLDER)
        || path.ends_with(LOC_EXTENSION)
        || path.starts_with(CONFLICT_IGNORED_FOLDER)
        || path.contains(&format!("/{CONFLICT_IGNORED_FOLDER}"))
        || CONFLICT_IGNORED_FILES
            .iter()
            .any(|name| path == *name || path.ends_with(&format!("/{name}")))
}

fn companion_image<'a>(entries: &'a [SourceEntry], stem: &str) -> Option<&'a SourceEntry> {
    entries.iter().find(|entry| {
        let name = file_name_of(&entry.path);
        stem_of(name) == stem
            && extension_of(name)
                .is_some_and(|extension| IMAGE_EXTENSIONS.contains(&extension.as_str()))
    })
}

impl FolderContents {
    fn read(folder: &Path) -> Result<Self, AppError> {
        let mut contents = Self {
            folder_name: file_name_string(folder),
            pack_files: Vec::new(),
            image_files: Vec::new(),
            size_bytes: 0,
        };
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let metadata = entry.metadata()?;
            if metadata.is_file() {
                contents.size_bytes += metadata.len();
                contents.record_file(entry.path());
            }
        }
        Ok(contents)
    }

    fn record_file(&mut self, file: PathBuf) {
        let Some(extension) = extension_of(&file) else {
            return;
        };
        if extension == PACK_EXTENSION {
            self.pack_files.push(file);
        } else if IMAGE_EXTENSIONS.contains(&extension.as_str()) {
            self.image_files.push(file);
        }
    }

    fn into_mod_info(self) -> ModInfo {
        let pack = match self.pack_files.as_slice() {
            [pack] => Some(pack),
            _ => None,
        };
        let problem = match self.pack_files.len() {
            0 => Some(ModProblem::Game(NO_PACK_FILE)),
            1 => None,
            _ => Some(ModProblem::Game(MANY_PACK_FILES)),
        };
        ModInfo {
            game_files: pack
                .and_then(|pack| pack.file_name())
                .map(|name| name.to_string_lossy().into_owned())
                .into_iter()
                .collect(),
            title: pack
                .and_then(|pack| pack.file_stem())
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_else(|| self.folder_name.clone()),
            preview_file: self.pick_preview(pack),
            size_bytes: self.size_bytes,
            problem,
        }
    }

    fn pick_preview(&self, pack: Option<&PathBuf>) -> Option<PathBuf> {
        let stem = pack.and_then(|pack| pack.file_stem());
        for image in &self.image_files {
            if image.file_stem() == stem {
                return Some(image.clone());
            }
        }
        self.image_files.first().cloned()
    }
}
