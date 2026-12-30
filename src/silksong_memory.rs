use core::mem;

use alloc::format;
use alloc::{
    boxed::Box,
    string::{String, ToString},
    vec::Vec,
};
use asr::{
    future::next_tick,
    game_engine::unity::mono::{self, UnityPointer},
    timer::TimerState,
    watcher::Pair,
    Address64, Process,
};
use bytemuck::CheckedBitPattern;
use utf16_lit::utf16;

// --------------------------------------------------------

static SILKSONG_NAMES: [&str; 2] = [
    "Hollow Knight Silksong.exe", // Windows
    "Hollow Knight Silksong",     // Mac, Linux
];

// const PRE_MENU_INTRO: &str = "Pre_Menu_Intro";
pub const MENU_TITLE: &str = "Menu_Title";
pub const QUIT_TO_MENU: &str = "Quit_To_Menu";
pub const PERMA_DEATH: &str = "PermaDeath";
pub const OPENING_SEQUENCE: &str = "Opening_Sequence";
pub static OPENING_SCENES: [&str; 1] = [OPENING_SEQUENCE];

pub static DEATH_RESPAWN_MARKER_INIT: &str = "Death Respawn Marker Init";

// static NON_PLAY_SCENES: [&str; 5] = [PRE_MENU_INTRO, MENU_TITLE, QUIT_TO_MENU, OPENING_SEQUENCE, PERMA_DEATH];

pub const CINEMATIC_STAG_TRAVEL: &str = "Cinematic_Stag_travel";
pub const CINEMATIC_SUBMARINE_TRAVEL: &str = "Cinematic_Submarine_travel";
static DISCONTINUITY_SCENE_NAMES: [&str; 3] = [
    "Demo Start",
    CINEMATIC_STAG_TRAVEL,
    CINEMATIC_SUBMARINE_TRAVEL,
];

static BAD_SCENE_NAMES: [&str; 11] = [
    "Untagged",
    "left1",
    "oncomplete",
    "Attack Range",
    "onstart",
    "position",
    "looptype",
    "integer1",
    "gameObject",
    "eventTarget",
    "material",
];

/*
public enum GameState
{
    INACTIVE,
    MAIN_MENU,
    LOADING,
    ENTERING_LEVEL,
    PLAYING,
    PAUSED,
    EXITING_LEVEL,
    CUTSCENE,
    PRIMER
}
*/
pub const GAME_STATE_INACTIVE: i32 = 0;
pub const GAME_STATE_MAIN_MENU: i32 = 1;
pub const GAME_STATE_LOADING: i32 = 2;
pub const GAME_STATE_ENTERING_LEVEL: i32 = 3;
pub const GAME_STATE_PLAYING: i32 = 4;
// pub const GAME_STATE_PAUSED: i32 = 5;
pub const GAME_STATE_EXITING_LEVEL: i32 = 6;
pub const GAME_STATE_CUTSCENE: i32 = 7;

pub static NON_MENU_GAME_STATES: [i32; 2] = [GAME_STATE_PLAYING, GAME_STATE_CUTSCENE];

/*
public enum UIState
{
    INACTIVE,
    MAIN_MENU_HOME,
    LOADING,
    CUTSCENE,
    PLAYING,
    PAUSED,
    OPTIONS
}
*/
pub const UI_STATE_MAIN_MENU: i32 = 1;
pub const UI_STATE_CUTSCENE: i32 = 3;
pub const UI_STATE_PLAYING: i32 = 4;
pub const UI_STATE_PAUSED: i32 = 5;

pub const SLOT_STATE_BLACK_THREAD_INFECTED: i32 = 9;

/*
public enum HeroTransitionState
{
    WAITING_TO_TRANSITION,
    EXITING_SCENE,
    WAITING_TO_ENTER_LEVEL,
    ENTERING_SCENE,
    DROPPING_DOWN
}
*/
// HERO_TRANSITION_STATE 0: N/A, not in transition
// HERO_TRANSITION_STATE 1: Exiting scene
// HERO_TRANSITION_STATE 2, 3: Waiting to enter, Entering?
pub const HERO_TRANSITION_STATE_WAITING_TO_ENTER_LEVEL: i32 = 2;

pub struct StringListOffsets {
    string_len: u64,
    string_contents: u64,
    /*
    list_array: u64,
    array_len: u64,
    array_contents: u64,
    */
}

impl StringListOffsets {
    fn new() -> StringListOffsets {
        StringListOffsets {
            string_len: 0x10,
            string_contents: 0x14,
            /*
            list_array: 0x10,
            array_len: 0x18,
            array_contents: 0x20,
            */
        }
    }
}

// --------------------------------------------------------

pub fn attach_silksong() -> Option<Process> {
    SILKSONG_NAMES.into_iter().find_map(Process::attach)
}

pub fn is_menu(s: &str) -> bool {
    s.is_empty() || s == MENU_TITLE || s == QUIT_TO_MENU || s == PERMA_DEATH
}

/*
depending on Game version, MainMenuState may be either:
```
public enum MainMenuState
{
    LOGO,
    MAIN_MENU,
    OPTIONS_MENU,
    GAMEPAD_MENU,
    KEYBOARD_MENU,
    SAVE_PROFILES,
    ...
}
```
or:
```
public enum MainMenuState
{
    LOGO,
    MAIN_MENU,
    OPTIONS_MENU,
    GAMEPAD_MENU,
    ADVANCED_GAMEPAD_MENU,
    KEYBOARD_MENU,
    SAVE_PROFILES,
    ...
}
*/
pub fn is_menu_state_save_profiles(menu_state: i32, version: &str) -> bool {
    match menu_state {
        5 => is_version_without_advanced_gamepad_menu(version),
        6 => !is_version_without_advanced_gamepad_menu(version),
        _ => false,
    }
}

fn is_version_without_advanced_gamepad_menu(version: &str) -> bool {
    let version_vec: Vec<&str> = version.split(".").collect();
    match &version_vec[..] {
        ["1", "0", revision] => revision.parse().is_ok_and(|r: i32| r < 29280),
        _ => false,
    }
}

fn slot_black_threaded(
    mem: &Memory,
    state: &UnityPointer<4>,
    black_thread_impacts_left: &UnityPointer<4>,
) -> Option<bool> {
    let s: i32 = mem.deref(state).ok()?;
    if s == SLOT_STATE_BLACK_THREAD_INFECTED {
        let i: i32 = mem.deref(black_thread_impacts_left).ok()?;
        if i > 0 {
            return Some(true);
        }
    }
    Some(false)
}

pub fn get_any_slot_black_threaded(e: Option<&Env>) -> Option<bool> {
    let Env { mem, gm, .. } = e?;
    Some(
        slot_black_threaded(
            mem,
            &gm.slot_one_state,
            &gm.slot_one_black_thread_impacts_left,
        )? || slot_black_threaded(
            mem,
            &gm.slot_two_state,
            &gm.slot_two_black_thread_impacts_left,
        )? || slot_black_threaded(
            mem,
            &gm.slot_three_state,
            &gm.slot_three_black_thread_impacts_left,
        )? || slot_black_threaded(
            mem,
            &gm.slot_four_state,
            &gm.slot_four_black_thread_impacts_left,
        )?,
    )
}

pub fn is_discontinuity_scene(s: &str) -> bool {
    DISCONTINUITY_SCENE_NAMES.contains(&s)
}

fn is_game_state_non_menu(gs: i32) -> bool {
    NON_MENU_GAME_STATES.contains(&gs)
}

pub fn starts_with_any(full: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|prefix| full.starts_with(prefix))
}

// --------------------------------------------------------

macro_rules! declare_pointers {
    ( $g:ident { $( $f:ident : $t:ty = $e:expr ),*, } ) => {
        pub struct $g {
            $( pub $f : $t ),*,
        }

        impl $g {
            pub fn new() -> $g {
                $g {
                    $( $f : $e ),*,
                }
            }
        }

        impl Default for $g {
            fn default() -> Self {
                Self::new()
            }
        }
    };
}

declare_pointers!(GameManagerPointers {
    scene_name: UnityPointer<2> = UnityPointer::new("GameManager", 0, &["_instance", "sceneName"]),
    next_scene_name: UnityPointer<2> = UnityPointer::new("GameManager", 0, &["_instance", "nextSceneName"]),
    entry_gate_name: UnityPointer<2> = UnityPointer::new("GameManager", 0, &["_instance", "entryGateName"]),
    game_state: UnityPointer<2> = UnityPointer::new("GameManager", 0, &["_instance", "<GameState>k__BackingField"]),
    ui_state_vanilla: UnityPointer<3> = UnityPointer::new(
        "GameManager",
        0,
        &["_instance", "<ui>k__BackingField", "uiState"],
    ),
    menu_state_vanilla: UnityPointer<3> = UnityPointer::new(
        "GameManager",
        0,
        &["_instance", "<ui>k__BackingField", "menuState"],
    ),
    slot_one_state: UnityPointer<4> = UnityPointer::new(
        "GameManager",
        0,
        &["_instance", "<ui>k__BackingField", "slotOne", "State"],
    ),
    slot_one_black_thread_impacts_left: UnityPointer<4> = UnityPointer::new(
        "GameManager",
        0,
        &["_instance", "<ui>k__BackingField", "slotOne", "blackThreadImpactsLeft"],
    ),
    slot_two_state: UnityPointer<4> = UnityPointer::new(
        "GameManager",
        0,
        &["_instance", "<ui>k__BackingField", "slotTwo", "State"],
    ),
    slot_two_black_thread_impacts_left: UnityPointer<4> = UnityPointer::new(
        "GameManager",
        0,
        &["_instance", "<ui>k__BackingField", "slotTwo", "blackThreadImpactsLeft"],
    ),
    slot_three_state: UnityPointer<4> = UnityPointer::new(
        "GameManager",
        0,
        &["_instance", "<ui>k__BackingField", "slotThree", "State"],
    ),
    slot_three_black_thread_impacts_left: UnityPointer<4> = UnityPointer::new(
        "GameManager",
        0,
        &["_instance", "<ui>k__BackingField", "slotThree", "blackThreadImpactsLeft"],
    ),
    slot_four_state: UnityPointer<4> = UnityPointer::new(
        "GameManager",
        0,
        &["_instance", "<ui>k__BackingField", "slotFour", "State"],
    ),
    slot_four_black_thread_impacts_left: UnityPointer<4> = UnityPointer::new(
        "GameManager",
        0,
        &["_instance", "<ui>k__BackingField", "slotFour", "blackThreadImpactsLeft"],
    ),
    accepting_input: UnityPointer<3> = UnityPointer::new(
        "GameManager",
        0,
        &[
            "_instance",
            "<inputHandler>k__BackingField",
            "acceptingInput",
        ],
    ),
    hazard_death: UnityPointer<4> = UnityPointer::new(
        "GameManager",
        0,
        &[
            "_instance",
            "<hero_ctrl>k__BackingField",
            "cState",
            "hazardDeath",
        ],
    ),
    hazard_respawning: UnityPointer<4> = UnityPointer::new(
        "GameManager",
        0,
        &[
            "_instance",
            "<hero_ctrl>k__BackingField",
            "cState",
            "hazardRespawning",
        ],
    ),
    hero_recoil_frozen: UnityPointer<4> = UnityPointer::new(
        "GameManager",
        0,
        &[
            "_instance",
            "<hero_ctrl>k__BackingField",
            "cState",
            "recoilFrozen",
        ],
    ),
    hero_is_maggoted: UnityPointer<4> = UnityPointer::new(
        "GameManager",
        0,
        &[
            "_instance",
            "<hero_ctrl>k__BackingField",
            "cState",
            "isMaggoted",
        ],
    ),
    hero_transition_state: UnityPointer<3> = UnityPointer::new(
        "GameManager",
        0,
        &["_instance", "<hero_ctrl>k__BackingField", "transitionState"],
    ),
    scene_load: UnityPointer<2> = UnityPointer::new(
        "GameManager",
        0,
        &["_instance", "sceneLoad"],
    ),
    scene_load_wait_for_fade: UnityPointer<3> = UnityPointer::new(
        "GameManager",
        0,
        &["_instance", "sceneLoad", "<WaitForFade>k__BackingField"],
    ),
});

#[inline(never)]
fn pdp(key: &'static str) -> UnityPointer<3> {
    UnityPointer::new("GameManager", 0, &["_instance", "playerData", key])
}

declare_pointers!(PlayerDataPointers {
    version: UnityPointer<3> = pdp("version"),
    disable_pause: UnityPointer<3> = pdp("disablePause"),
    is_inventory_open: UnityPointer<3> = pdp("isInventoryOpen"),
    health: UnityPointer<3> = pdp("health"),
    max_health_base: UnityPointer<3> = pdp("maxHealthBase"),
    heart_pieces: UnityPointer<3> = pdp("heartPieces"),
    at_bench: UnityPointer<3> = pdp("atBench"),
    respawn_scene: UnityPointer<3> = pdp("respawnScene"),
    defeated_moss_mother: UnityPointer<3> = pdp("defeatedMossMother"),
    has_needle_throw: UnityPointer<3> = pdp("hasNeedleThrow"),
    has_parry: UnityPointer<3> = pdp("hasParry"),
    has_thread_sphere: UnityPointer<3> = pdp("hasThreadSphere"),
    has_silk_charge: UnityPointer<3> = pdp("hasSilkCharge"),
    has_silk_bomb: UnityPointer<3> = pdp("hasSilkBomb"),
    has_silk_boss_needle: UnityPointer<3> = pdp("hasSilkBossNeedle"),
    has_bonebottom_simple_key: UnityPointer<3> = pdp("PurchasedBonebottomFaithToken"),
    collected_dust_cage_key: UnityPointer<3> = pdp("CollectedDustCageKey"),
    merchant_enclave_simple_key: UnityPointer<3> = pdp("MerchantEnclaveSimpleKey"),
    defeated_bell_beast: UnityPointer<3> = pdp("defeatedBellBeast"),
    bell_shrine_bone_forest: UnityPointer<3> = pdp("bellShrineBoneForest"),
    has_dash: UnityPointer<3> = pdp("hasDash"),
    defeated_lace1: UnityPointer<3> = pdp("defeatedLace1"),
    bell_shrine_wilds: UnityPointer<3> = pdp("bellShrineWilds"),
    has_brolly: UnityPointer<3> = pdp("hasBrolly"),
    defeated_song_golem: UnityPointer<3> = pdp("defeatedSongGolem"),
    bell_shrine_greymoor: UnityPointer<3> = pdp("bellShrineGreymoor"),
    greymoor_04_battle_completed: UnityPointer<3> = pdp("greymoor_04_battleCompleted"),
    defeated_vampire_gnat_boss: UnityPointer<3> = pdp("defeatedVampireGnatBoss"),
    encountered_sister_splinter: UnityPointer<3> = pdp("encounteredSplinterQueen"),
    defeated_sister_splinter: UnityPointer<3> = pdp("defeatedSplinterQueen"),
    has_wall_jump: UnityPointer<3> = pdp("hasWalljump"),
    encountered_spinner: UnityPointer<3> = pdp("encounteredSpinner"),
    spinner_defeated: UnityPointer<3> = pdp("spinnerDefeated"),
    bell_shrine_bellhart: UnityPointer<3> = pdp("bellShrineBellhart"),
    bell_shrine_shellwood: UnityPointer<3> = pdp("bellShrineShellwood"),
    encountered_last_judge: UnityPointer<3> = pdp("encounteredLastJudge"),
    defeated_last_judge: UnityPointer<3> = pdp("defeatedLastJudge"),
    defeated_phantom: UnityPointer<3> = pdp("defeatedPhantom"),
    act2_started: UnityPointer<3> = pdp("act2Started"),
    encountered_cogwork_dancers: UnityPointer<3> = pdp("encounteredCogworkDancers"),
    defeated_cogwork_dancers: UnityPointer<3> = pdp("defeatedCogworkDancers"),
    woke_song_chevalier: UnityPointer<3> = pdp("wokeSongChevalier"),
    encountered_song_chevalier_boss: UnityPointer<3> = pdp("encounteredSongChevalierBoss"),
    defeated_song_chevalier_boss: UnityPointer<3> = pdp("defeatedSongChevalierBoss"),
    completed_library_entry_battle: UnityPointer<3> = pdp("completedLibraryEntryBattle"),
    encountered_trobbio: UnityPointer<3> = pdp("encounteredTrobbio"),
    defeated_trobbio: UnityPointer<3> = pdp("defeatedTrobbio"),
    encountered_tormented_trobbio: UnityPointer<3> = pdp("encounteredTormentedTrobbio"),
    defeated_tormented_trobbio: UnityPointer<3> = pdp("defeatedTormentedTrobbio"),
    has_harpoon_dash: UnityPointer<3> = pdp("hasHarpoonDash"),
    hang04_battle: UnityPointer<3> = pdp("hang04Battle"),
    defeated_lace_tower: UnityPointer<3> = pdp("defeatedLaceTower"),
    has_melody_librarian: UnityPointer<3> = pdp("HasMelodyLibrarian"),
    has_melody_conductor: UnityPointer<3> = pdp("HasMelodyConductor"),
    has_melody_architect: UnityPointer<3> = pdp("HasMelodyArchitect"),
    unlocked_melody_lift: UnityPointer<3> = pdp("UnlockedMelodyLift"),
    unlocked_bay_submersible: UnityPointer<3> = pdp("UnlockedBaySubmersible"),
    blue_whale_encountered: UnityPointer<3> = pdp("blueWhale_encountered"),
    bay_pirate_boss_final_encountered: UnityPointer<3> = pdp("bayPirateBossFinalEncountered"),
    defeated_bay_gull: UnityPointer<3> = pdp("defeatedBayGull"),
    destroyed_bay_galleon_engine: UnityPointer<3> = pdp("destroyedBayGalleonEngine"),
    collected_pirate_lodestone: UnityPointer<3> = pdp("collectedPirateLodestone"),
    encountered_kelp_pirate_crew: UnityPointer<3> = pdp("encounteredKelpPirateCrew"),
    defeated_kelp_pirate_crew: UnityPointer<3> = pdp("defeatedKelpPirateCrew"),
    defeated_bay_town_assault: UnityPointer<3> = pdp("defeatedBayTownAssault"),
    encountered_blue_angel: UnityPointer<3> = pdp("encounteredBlueAngel"),
    defeated_blue_angel: UnityPointer<3> = pdp("defeatedBlueAngel"),
    has_lava_lure: UnityPointer<3> = pdp("hasLavaLure"),
    has_locket_lure: UnityPointer<3> = pdp("HasLocketLure"),
    nail_upgrades: UnityPointer<3> = pdp("nailUpgrades"),
    silk_max: UnityPointer<3> = pdp("silkMax"),
    silk_spool_parts: UnityPointer<3> = pdp("silkSpoolParts"),
    completed_memory_reaper: UnityPointer<3> = pdp("completedMemory_reaper"),
    completed_memory_wanderer: UnityPointer<3> = pdp("completedMemory_wanderer"),
    completed_memory_beast: UnityPointer<3> = pdp("completedMemory_beast"),
    completed_memory_toolmaster: UnityPointer<3> = pdp("completedMemory_toolmaster"),
    completed_memory_witch: UnityPointer<3> = pdp("completedMemory_witch"),
    gained_curse: UnityPointer<3> = pdp("gainedCurse"),
    belltown_doctor_cured_curse: UnityPointer<3> = pdp("BelltownDoctorCuredCurse"),
    belltown_doctor_convo: UnityPointer<3> = pdp("BelltownDoctorConvo"),
    completed_memory_shaman: UnityPointer<3> = pdp("completedMemory_shaman"),
    completed_memory_seafarer: UnityPointer<3> = pdp("completedMemory_seafarer"),
    has_bound_crest_upgrader: UnityPointer<3> = pdp("HasBoundCrestUpgrader"),
    current_crest_id: UnityPointer<3> = pdp("CurrentCrestID"),
    unlocked_extra_blue_slot: UnityPointer<3> = pdp("UnlockedExtraBlueSlot"),
    unlocked_extra_yellow_slot: UnityPointer<3> = pdp("UnlockedExtraYellowSlot"),
    tool_pouch_upgrades: UnityPointer<3> = pdp("ToolPouchUpgrades"),
    tool_kit_upgrades: UnityPointer<3> = pdp("ToolKitUpgrades"),

    defeated_wisp_pyre_effigy: UnityPointer<3> =  pdp("defeatedWispPyreEffigy"),
    has_slab_key_a: UnityPointer<3> =  pdp("HasSlabKeyA"),
    has_slab_key_b: UnityPointer<3> =  pdp("HasSlabKeyB"),
    has_slab_key_c: UnityPointer<3> =  pdp("HasSlabKeyC"),
    encountered_first_weaver: UnityPointer<3> =  pdp("encounteredFirstWeaver"),
    defeated_first_weaver: UnityPointer<3> = pdp("defeatedFirstWeaver"),
    encountered_ant_trapper: UnityPointer<3> = pdp("encounteredAntTrapper"),
    defeated_ant_trapper: UnityPointer<3> = pdp("defeatedAntTrapper"),
    skarrgard_2_defeated: UnityPointer<3> = pdp("ant21_InitBattleCompleted"),
    skarrgard_3_defeated: UnityPointer<3> = pdp("defeatedGuardBoneEast25"),

    savedflea_ant_03: UnityPointer<3> = pdp("SavedFlea_Ant_03"),
    savedflea_belltown_04: UnityPointer<3> = pdp("SavedFlea_Belltown_04"),
    savedflea_bone_06: UnityPointer<3> = pdp("SavedFlea_Bone_06"),
    savedflea_bone_east_05: UnityPointer<3> = pdp("SavedFlea_Bone_East_05"),
    savedflea_bone_east_10_church: UnityPointer<3> = pdp("SavedFlea_Bone_East_10_Church"),
    savedflea_bone_east_17b: UnityPointer<3> = pdp("SavedFlea_Bone_East_17b"),
    savedflea_coral_24: UnityPointer<3> = pdp("SavedFlea_Coral_24"),
    savedflea_coral_35: UnityPointer<3> = pdp("SavedFlea_Coral_35"),
    savedflea_crawl_06: UnityPointer<3> = pdp("SavedFlea_Crawl_06"),
    savedflea_dock_03d: UnityPointer<3> = pdp("SavedFlea_Dock_03d"),
    savedflea_dock_16: UnityPointer<3> = pdp("SavedFlea_Dock_16"),
    savedflea_dust_09: UnityPointer<3> = pdp("SavedFlea_Dust_09"),
    savedflea_dust_12: UnityPointer<3> = pdp("SavedFlea_Dust_12"),
    savedflea_greymoor_06: UnityPointer<3> = pdp("SavedFlea_Greymoor_06"),
    savedflea_greymoor_15b: UnityPointer<3> = pdp("SavedFlea_Greymoor_15b"),
    savedflea_library_01: UnityPointer<3> = pdp("SavedFlea_Library_01"),
    savedflea_library_09: UnityPointer<3> = pdp("SavedFlea_Library_09"),
    savedflea_peak_05c: UnityPointer<3> = pdp("SavedFlea_Peak_05c"),
    savedflea_shadow_10: UnityPointer<3> = pdp("SavedFlea_Shadow_10"),
    savedflea_shadow_28: UnityPointer<3> = pdp("SavedFlea_Shadow_28"),
    savedflea_shellwood_03: UnityPointer<3> = pdp("SavedFlea_Shellwood_03"),
    savedflea_slab_06: UnityPointer<3> = pdp("SavedFlea_Slab_06"),
    savedflea_slab_cell: UnityPointer<3> = pdp("SavedFlea_Slab_Cell"),
    savedflea_song_11: UnityPointer<3> = pdp("SavedFlea_Song_11"),
    savedflea_song_14: UnityPointer<3> = pdp("SavedFlea_Song_14"),
    savedflea_under_21: UnityPointer<3> = pdp("SavedFlea_Under_21"),
    savedflea_under_23: UnityPointer<3> = pdp("SavedFlea_Under_23"),
    tamed_giant_flea: UnityPointer<3> = pdp("tamedGiantFlea"),
    met_troupe_hunter_wild: UnityPointer<3> = pdp("MetTroupeHunterWild"),
    caravan_lech_saved: UnityPointer<3> = pdp("CaravanLechSaved"),

    unlocked_aqueduct_station: UnityPointer<3> = pdp("UnlockedAqueductStation"),
    unlocked_belltown_station: UnityPointer<3> = pdp("UnlockedBelltownStation"),
    unlocked_boneforest_east_station: UnityPointer<3> = pdp("UnlockedBoneforestEastStation"),
    unlocked_city_station: UnityPointer<3> = pdp("UnlockedCityStation"),
    unlocked_coral_tower_station: UnityPointer<3> = pdp("UnlockedCoralTowerStation"),
    unlocked_docks_station: UnityPointer<3> = pdp("UnlockedDocksStation"),
    unlocked_greymoor_station: UnityPointer<3> = pdp("UnlockedGreymoorStation"),
    unlocked_peak_station: UnityPointer<3> = pdp("UnlockedPeakStation"),
    unlocked_shadow_station: UnityPointer<3> = pdp("UnlockedShadowStation"),
    unlocked_shellwood_station: UnityPointer<3> = pdp("UnlockedShellwoodStation"),

    unlocked_song_tube: UnityPointer<3> = pdp("UnlockedSongTube"),
    unlocked_under_tube: UnityPointer<3> = pdp("UnlockedUnderTube"),
    unlocked_city_bellway_tube: UnityPointer<3> = pdp("UnlockedCityBellwayTube"),
    unlocked_hang_tube: UnityPointer<3> = pdp("UnlockedHangTube"),
    unlocked_enclave_tube: UnityPointer<3> = pdp("UnlockedEnclaveTube"),
    unlocked_arborium_tube: UnityPointer<3> = pdp("UnlockedArboriumTube"),

    seen_mapper_bonetown: UnityPointer<3> = pdp("SeenMapperBonetown"),
    seen_mapper_bone_forest: UnityPointer<3> = pdp("SeenMapperBoneForest"),
    seen_mapper_docks: UnityPointer<3> = pdp("SeenMapperDocks"),
    seen_mapper_wilds: UnityPointer<3> = pdp("SeenMapperWilds"),
    seen_mapper_crawl: UnityPointer<3> = pdp("SeenMapperCrawl"),
    seen_mapper_greymoor: UnityPointer<3> = pdp("SeenMapperGreymoor"),
    seen_mapper_bellhart: UnityPointer<3> = pdp("SeenMapperBellhart"),
    seen_mapper_shellwood: UnityPointer<3> = pdp("SeenMapperShellwood"),
    seen_mapper_hunters_nest: UnityPointer<3> = pdp("SeenMapperHuntersNest"),
    seen_mapper_judge_steps: UnityPointer<3> = pdp("SeenMapperJudgeSteps"),
    seen_mapper_dustpens: UnityPointer<3> = pdp("SeenMapperDustpens"),
    seen_mapper_peak: UnityPointer<3> = pdp("SeenMapperPeak"),
    seen_mapper_shadow: UnityPointer<3> = pdp("SeenMapperShadow"),
    seen_mapper_coral_caverns: UnityPointer<3> = pdp("SeenMapperCoralCaverns"),

    has_moss_grotto_map: UnityPointer<3> = pdp("HasMossGrottoMap"),
    has_boneforest_map: UnityPointer<3> = pdp("HasBoneforestMap"),
    has_docks_map: UnityPointer<3> = pdp("HasDocksMap"),
    has_wilds_map: UnityPointer<3> = pdp("HasWildsMap"),
    has_crawl_map: UnityPointer<3> = pdp("HasCrawlMap"),
    has_greymoor_map: UnityPointer<3> = pdp("HasGreymoorMap"),
    has_bellhart_map: UnityPointer<3> = pdp("HasBellhartMap"),
    has_shellwood_map: UnityPointer<3> = pdp("HasShellwoodMap"),
    has_hunters_nest_map: UnityPointer<3> = pdp("HasHuntersNestMap"),
    has_judge_steps_map: UnityPointer<3> = pdp("HasJudgeStepsMap"),
    has_dustpens_map: UnityPointer<3> = pdp("HasDustpensMap"),
    has_peak_map: UnityPointer<3> = pdp("HasPeakMap"),
    has_swamp_map: UnityPointer<3> = pdp("HasSwampMap"),
    has_coral_map: UnityPointer<3> = pdp("HasCoralMap"),

    met_city_merchant_enclave: UnityPointer<3> = pdp("MetCityMerchantEnclave"),
    met_sherma_enclave: UnityPointer<3> = pdp("metShermaEnclave"),
    unlocked_dust_cage: UnityPointer<3> = pdp("UnlockedDustCage"),
    green_prince_location: UnityPointer<3> = pdp("GreenPrinceLocation"),
    seen_fleatopia_empty: UnityPointer<3> = pdp("SeenFleatopiaEmpty"),
    flea_games_started: UnityPointer<3> = pdp("FleaGamesStarted"),
    flea_games_ended: UnityPointer<3> = pdp("FleaGamesEnded"),
    has_charge_slash: UnityPointer<3> = pdp("hasChargeSlash"),
    has_double_jump: UnityPointer<3> = pdp("hasDoubleJump"),
    has_super_jump: UnityPointer<3> = pdp("hasSuperJump"),
    has_fast_travel_teleport: UnityPointer<3> = pdp("UnlockedFastTravelTeleport"),
    has_needolin_memory_powerup: UnityPointer<3> = pdp("hasNeedolinMemoryPowerup"),
    completed_cog_10_abyss_battle: UnityPointer<3> = pdp("completedCog10_abyssBattle"),
    encountered_flower_queen: UnityPointer<3> = pdp("encounteredFlowerQueen"),
    defeated_flower_queen: UnityPointer<3> = pdp("defeatedFlowerQueen"),
    collected_heart_flower: UnityPointer<3> = pdp("CollectedHeartFlower"),
    encountered_coral_king: UnityPointer<3> = pdp("encounteredCoralKing"),
    defeated_coral_king: UnityPointer<3> = pdp("defeatedCoralKing"),
    collected_heart_coral: UnityPointer<3> = pdp("CollectedHeartCoral"),
    defeated_ant_queen: UnityPointer<3> = pdp("defeatedAntQueen"),
    collected_heart_hunter: UnityPointer<3> = pdp("CollectedHeartHunter"),
    encountered_clover_dancers: UnityPointer<3> = pdp("encounteredCloverDancers"),
    defeated_clover_dancers: UnityPointer<3> = pdp("defeatedCloverDancers"),
    collected_heart_clover: UnityPointer<3> = pdp("CollectedHeartClover"),
    completed_red_memory: UnityPointer<3> = pdp("CompletedRedMemory"),
    belltown_greeter_house_full_dlg: UnityPointer<3> = pdp("BelltownGreeterHouseFullDlg"),
    orbs_02c: UnityPointer<3> = pdp("memoryOrbs_Clover_02c_A"),
    orbs_03: UnityPointer<3> = pdp("memoryOrbs_Clover_03_B"),
    orbs_06: UnityPointer<3> = pdp("memoryOrbs_Clover_06_A"),
    orbs_11: UnityPointer<3> = pdp("memoryOrbs_Clover_11"),
    orbs_16_b: UnityPointer<3> = pdp("memoryOrbs_Clover_16_B"),
    orbs_16_c: UnityPointer<3> = pdp("memoryOrbs_Clover_16_C"),
    orbs_21: UnityPointer<3> = pdp("memoryOrbs_Clover_21"),
    orbs_18_a: UnityPointer<3> = pdp("memoryOrbs_Clover_18_A"),
    orbs_18_b: UnityPointer<3> = pdp("memoryOrbs_Clover_18_B"),
    orbs_18_c: UnityPointer<3> = pdp("memoryOrbs_Clover_18_C"),
    orbs_18_d: UnityPointer<3> = pdp("memoryOrbs_Clover_18_D"),
    orbs_18_e: UnityPointer<3> = pdp("memoryOrbs_Clover_18_E"),
    orbs_19: UnityPointer<3> = pdp("memoryOrbs_Clover_19"),
    defeated_white_cloverstag: UnityPointer<3> = pdp("defeatedWhiteCloverstag"),
    summoned_lake_orbs: UnityPointer<3> = pdp("summonedLakeOrbs"),
    defeated_dock_foremen: UnityPointer<3> = pdp("defeatedDockForemen"),
    defeated_swamp_shaman: UnityPointer<3> = pdp("DefeatedSwampShaman"),
    defeated_bone_flyer_giant: UnityPointer<3> = pdp("defeatedBoneFlyerGiant"),
    defeated_roach_keeper_chef: UnityPointer<3> = pdp("defeatedRoachkeeperChef"),
    defeated_brood_mother: UnityPointer<3> = pdp("defeatedBroodMother"),
    defeated_bone_flyer_giant_golem_scene: UnityPointer<3> = pdp("defeatedBoneFlyerGiantGolemScene"),
    caravan_troupe_location: UnityPointer<3> = pdp("CaravanTroupeLocation"),
    belltown_relic_dealer_gave_relic: UnityPointer<3> = pdp("BelltownRelicDealerGaveRelic"),
    visited_ward: UnityPointer<3> = pdp("visitedWard"),
    collected_ward_key: UnityPointer<3> = pdp("collectedWardKey"),
    collected_ward_boss_key: UnityPointer<3> = pdp("collectedWardBossKey"),
    ward_boss_encountered: UnityPointer<3> = pdp("wardBossEncountered"),
    ward_boss_defeated: UnityPointer<3> = pdp("wardBossDefeated"),
    met_gourmand_servant: UnityPointer<3> = pdp("MetGourmandServant"),
    gourmand_given_meat: UnityPointer<3> = pdp("GourmandGivenMeat"),
    got_gourmand_reward: UnityPointer<3> = pdp("GotGourmandReward"),
    belltown_greeter_met_time_passed: UnityPointer<3> = pdp("BelltownGreeterMetTimePassed"),
    bell_shrine_enclave: UnityPointer<3> = pdp("bellShrineEnclave"),
    skull_king_defeated: UnityPointer<3> = pdp("skullKingDefeated"),
    sherma_healer_active: UnityPointer<3> = pdp("shermaHealerActive"),
    city_merchant_saved: UnityPointer<3> = pdp("cityMerchantSaved"),
    enclave_merchant_saved: UnityPointer<3> = pdp("enclaveMerchantSaved"),
    caretaker_offered_snare_quest: UnityPointer<3> = pdp("CaretakerOfferedSnareQuest"),
    soul_snare_ready: UnityPointer<3> = pdp("soulSnareReady"),
    defeated_seth: UnityPointer<3> = pdp("defeatedSeth"),
    completed_abyss_ascent: UnityPointer<3> = pdp("completedAbyssAscent"),
    defeated_crawfather: UnityPointer<3> = pdp("defeatedCrowCourt"),
    ballow_moved_to_diving_bell: UnityPointer<3> = pdp("BallowMovedToDivingBell"),
    black_thread_world: UnityPointer<3> = pdp("blackThreadWorld"),
    defeated_coral_drillers: UnityPointer<3> = pdp("defeatedCoralDrillers"),
    defeated_zap_core_enemy: UnityPointer<3> = pdp("defeatedZapCoreEnemy"),
    defeated_coral_driller_solo: UnityPointer<3> = pdp("defeatedCoralDrillerSolo"),
    defeated_grey_warrior: UnityPointer<3> = pdp("defeatedGreyWarrior"),
    defeated_lost_garmond: UnityPointer<3> = pdp("garmondBlackThreadDefeated"),
    encountered_plasmified_zango: UnityPointer<3> = pdp("BlueAssistantEnemyEncountered"),
    encountered_lost_lace: UnityPointer<3> = pdp("EncounteredLostLace"),
    completion_percentage: UnityPointer<3> = pdp("completionPercentage"),

    nuu_memento_awarded: UnityPointer<3> = pdp("nuuMementoAwarded"),
    picked_up_crow_memento: UnityPointer<3> = pdp("PickedUpCrowMemento"),
    collected_memento_grey: UnityPointer<3> = pdp("CollectedMementoGrey"),
    collected_memento_sprintmaster: UnityPointer<3> = pdp("CollectedMementoSprintmaster"),
    flea_games_memento_given: UnityPointer<3> = pdp("FleaGamesMementoGiven"),
    bay_mansion_attendant_gave_memento: UnityPointer<3> = pdp("BayMansionAttendantGaveMemento"),

    // asr currently struggles to resolve these by name consistently
    // _instance.playerData.Tools.RuntimeData._version
    tools_version: UnityPointer<5> = UnityPointer::new("GameManager", 0, &["_instance", "playerData", "Tools", "0x18", "0x4c"]),
    // _instance.playerData.Tools.RuntimeData._entries
    tools_entries: UnityPointer<5> = UnityPointer::new("GameManager", 0, &["_instance", "playerData", "Tools", "0x18", "0x18"]),
    // _instance.playerData.Collectables.RuntimeData._version
    collectables_version: UnityPointer<5> = UnityPointer::new("GameManager", 0, &["_instance", "playerData", "Collectables", "0x18", "0x4c"]),
    // _instance.playerData.Collectables.RuntimeData._entries
    collectables_entries: UnityPointer<5> = UnityPointer::new("GameManager", 0, &["_instance", "playerData", "Collectables", "0x18", "0x18"]),
});

// --------------------------------------------------------

pub struct Memory<'a> {
    pub process: &'a Process,
    pub module: Box<mono::Module>,
    pub image: mono::Image,
    pub string_list_offsets: Box<StringListOffsets>,
}

impl Memory<'_> {
    pub async fn wait_attach<'a>(process: &'a Process) -> Memory<'a> {
        asr::print_message("Memory wait_attach: Module wait_attach...");
        next_tick().await;
        let mut found_module = false;
        let mut needed_retry = false;
        loop {
            let module = mono::Module::wait_attach_auto_detect(process).await;
            if !found_module {
                found_module = true;
                asr::print_message("Memory wait_attach: module get_default_image...");
                next_tick().await;
            }
            for _ in 0..0x10 {
                if let Some(image) = module.get_default_image(process) {
                    asr::print_message(&format!(
                        "Memory wait_attach: got module and image, pointer_size = {:?}",
                        module.get_pointer_size(),
                    ));
                    next_tick().await;
                    return Memory {
                        process,
                        module: Box::new(module),
                        image,
                        string_list_offsets: Box::new(StringListOffsets::new()),
                    };
                }
                next_tick().await;
            }
            if !needed_retry {
                needed_retry = true;
                asr::print_message("Memory wait_attach: retry...");
                next_tick().await;
            }
        }
    }

    pub fn deref<T: CheckedBitPattern, const CAP: usize>(
        &self,
        p: &UnityPointer<CAP>,
    ) -> Result<T, asr::Error> {
        p.deref(self.process, &self.module, &self.image)
    }

    pub fn read_string<const CAP: usize>(&self, p: &UnityPointer<CAP>) -> Option<String> {
        let a: Address64 = self.deref(p).ok()?;
        let n: u32 = self
            .process
            .read(a + self.string_list_offsets.string_len)
            .ok()?;
        if n >= 2048 {
            return None;
        }
        // n < 2048
        let w: Vec<u16> = self
            .process
            .read_vec(a + self.string_list_offsets.string_contents, n as usize)
            .ok()?;
        String::from_utf16(&w).ok()
    }
}

// --------------------------------------------------------

pub struct Env<'a> {
    pub mem: &'a Memory<'a>,
    pub pd: &'a PlayerDataPointers,
    pub gm: &'a GameManagerPointers,
}

impl<'a> Env<'a> {
    pub fn new(mem: &'a Memory, pd: &'a PlayerDataPointers, gm: &'a GameManagerPointers) -> Self {
        Self { mem, pd, gm }
    }
}

// --------------------------------------------------------

pub struct SceneStore {
    pub prev_scene_name: String,
    curr_scene_name: String,
    next_scene_name: String,
    new_data_curr: bool,
    new_data_next: bool,
    last_next: bool,
    last_changed: bool,
    last_scene_load_wait_for_fade: bool,
    pub split_this_transition: bool,
}

impl SceneStore {
    pub fn new() -> SceneStore {
        SceneStore {
            prev_scene_name: "".to_string(),
            curr_scene_name: "".to_string(),
            next_scene_name: "".to_string(),
            new_data_curr: false,
            new_data_next: false,
            last_next: true,
            last_changed: false,
            last_scene_load_wait_for_fade: false,
            split_this_transition: false,
        }
    }

    pub fn pair(&self) -> Pair<&str> {
        if self.last_next && self.next_scene_name != self.curr_scene_name {
            Pair {
                old: &self.curr_scene_name,
                current: &self.next_scene_name,
            }
        } else {
            Pair {
                old: &self.prev_scene_name,
                current: &self.curr_scene_name,
            }
        }
    }

    pub fn changed(&self) -> bool {
        self.last_changed && self.pair().changed()
    }

    pub fn new_curr_scene_name(&mut self, csn: String) {
        if !csn.is_empty()
            && csn != self.curr_scene_name
            && !BAD_SCENE_NAMES.contains(&csn.as_str())
        {
            self.prev_scene_name = mem::replace(&mut self.curr_scene_name, csn);
            #[cfg(debug_assertions)]
            asr::print_message(&format!("curr_scene_name: {}", self.curr_scene_name));
            self.new_data_curr = self.curr_scene_name != self.next_scene_name;
        }
    }

    pub fn new_next_scene_name(&mut self, nsn: String) {
        if !nsn.is_empty()
            && nsn != self.next_scene_name
            && !BAD_SCENE_NAMES.contains(&nsn.as_str())
        {
            self.next_scene_name = nsn;
            #[cfg(debug_assertions)]
            asr::print_message(&format!("next_scene_name: {}", self.next_scene_name));
            self.new_data_next = !self.next_scene_name.is_empty();
        }
    }

    pub fn transition_now(&mut self, e: &Env) -> bool {
        let Env { mem, gm, .. } = e;
        self.new_curr_scene_name(mem.read_string(&gm.scene_name).unwrap_or_default());
        let scene_load_null: bool = mem
            .deref(&gm.scene_load)
            .is_ok_and(|a: Address64| a.is_null());
        let scene_load_wait_for_fade: bool =
            mem.deref(&gm.scene_load_wait_for_fade).unwrap_or_default();
        if scene_load_null || !scene_load_wait_for_fade {
            self.new_next_scene_name(mem.read_string(&gm.next_scene_name).unwrap_or_default());
        }
        let new_scene_load_wait_for_fade_false =
            self.last_scene_load_wait_for_fade && !scene_load_wait_for_fade;
        self.last_scene_load_wait_for_fade = scene_load_wait_for_fade;

        if self.new_data_next {
            self.new_data_curr = false;
            self.new_data_next = false;
            self.last_next = true;
            self.last_changed = true;
            self.split_this_transition = false;
            #[cfg(debug_assertions)]
            asr::print_message(&format!(
                "curr {} -> next {}",
                self.curr_scene_name, self.next_scene_name
            ));
            true
        } else if self.new_data_curr {
            self.new_data_curr = false;
            if is_menu(&self.next_scene_name)
                && !is_menu(&self.prev_scene_name)
                && !is_menu(&self.curr_scene_name)
            {
                #[cfg(debug_assertions)]
                asr::print_message(&format!(
                    "IGNORING spurious curr {} during next {}",
                    self.curr_scene_name, self.next_scene_name
                ));
                return false;
            }
            self.last_next = false;
            self.last_changed = true;
            // avoid double-splitting AnyTransition / TransitionExcludingDiscontinuities
            if is_menu(&self.prev_scene_name) || is_menu(&self.curr_scene_name) {
                self.split_this_transition = false;
            }
            #[cfg(debug_assertions)]
            asr::print_message(&format!(
                "prev {} -> curr {}",
                self.prev_scene_name, self.curr_scene_name
            ));
            true
        } else if new_scene_load_wait_for_fade_false {
            self.last_changed = false;
            self.split_this_transition = false;
            #[cfg(debug_assertions)]
            asr::print_message(&format!(
                "curr {} =? next {}",
                self.curr_scene_name, self.next_scene_name
            ));
            true
        } else {
            false
        }
    }
}

impl Default for SceneStore {
    fn default() -> Self {
        Self::new()
    }
}

// --------------------------------------------------------

pub fn get_tools_version(mem: &Memory, pd: &PlayerDataPointers) -> Option<i32> {
    mem.deref(&pd.tools_version).ok()
}

pub fn find_tool(tool_utf16: &[u16], mem: &Memory, pd: &PlayerDataPointers) -> Option<(i32, bool)> {
    asr::print_message("Scanning tools");
    const MAX_TOOL_ID_LENGTH: usize = 32; // The longest seems to be 20 but I rounded up

    let buf = &mut [0; MAX_TOOL_ID_LENGTH][..tool_utf16.len()];

    let p_entries = mem.deref::<Address64, _>(&pd.tools_entries).ok()?;

    let len_entries = mem.process.read::<i32>(p_entries + 0x18).ok()?;

    if len_entries > 131 {
        return None;
    }

    for i in 0..len_entries {
        let p_string: Address64 = mem.process.read(p_entries + 0x28 + 0x18 * i).ok()?;

        if p_string.is_null() {
            continue;
        }

        let len_string: i32 = mem
            .process
            .read(p_string + mem.string_list_offsets.string_len)
            .ok()?;

        if len_string != tool_utf16.len() as i32 {
            continue;
        }

        mem.process
            .read_into_slice(p_string + mem.string_list_offsets.string_contents, buf)
            .ok()?;

        if buf != tool_utf16 {
            continue;
        }

        let is_unlocked: bool = mem.process.read(p_entries + 0x30 + 0x18 * i).ok()?;

        return Some((i, is_unlocked));
    }

    None
}

pub fn read_tool(i: i32, mem: &Memory, pd: &PlayerDataPointers) -> Option<bool> {
    let p_entries = mem.deref::<Address64, _>(&pd.tools_entries).ok()?;

    let is_unlocked: bool = mem.process.read(p_entries + 0x30 + 0x18 * i).ok()?;

    Some(is_unlocked)
}

// --------------------------------------------------------

pub fn get_collectables_version(mem: &Memory, pd: &PlayerDataPointers) -> Option<i32> {
    mem.deref(&pd.collectables_version).ok()
}

const COLLECTABLE_ENTRY_STRIDE: i32 = 0x20;
const COLLECTABLE_KEY_OFFSET: i32 = 0x28;
const COLLECTABLE_AMOUNT_OFFSET: i32 = 0x30;

pub fn find_collectable(
    item_utf16: &[u16],
    mem: &Memory,
    pd: &PlayerDataPointers,
) -> Option<(i32, i32)> {
    const MAX_ITEM_ID_LENGTH: usize = 32;

    // find_collectable may be called with empty
    // if the only interest is in reelbugs
    if item_utf16.is_empty() {
        return None;
    }

    let buf = &mut [0; MAX_ITEM_ID_LENGTH][..item_utf16.len()];

    let p_entries = mem.deref::<Address64, _>(&pd.collectables_entries).ok()?;

    let len_entries = mem.process.read::<i32>(p_entries + 0x18).ok()?;

    for i in 0..len_entries {
        let p_string: Address64 = mem
            .process
            .read(p_entries + COLLECTABLE_KEY_OFFSET + COLLECTABLE_ENTRY_STRIDE * i)
            .ok()?;

        if p_string.is_null() {
            continue;
        }

        let len_string: i32 = mem
            .process
            .read(p_string + mem.string_list_offsets.string_len)
            .ok()?;

        if len_string != item_utf16.len() as i32 {
            continue;
        }

        mem.process
            .read_into_slice(p_string + mem.string_list_offsets.string_contents, buf)
            .ok()?;

        if buf != item_utf16 {
            continue;
        }

        let amount: i32 = mem
            .process
            .read(p_entries + COLLECTABLE_AMOUNT_OFFSET + COLLECTABLE_ENTRY_STRIDE * i)
            .ok()?;

        return Some((i, amount));
    }

    None
}

pub fn read_collectable(i: i32, mem: &Memory, pd: &PlayerDataPointers) -> Option<i32> {
    let p_entries = mem.deref::<Address64, _>(&pd.collectables_entries).ok()?;

    mem.process
        .read(p_entries + COLLECTABLE_AMOUNT_OFFSET + COLLECTABLE_ENTRY_STRIDE * i)
        .ok()
}

pub fn find_reelbugs(mem: &Memory, pd: &PlayerDataPointers) -> Option<usize> {
    const MAX_ITEM_ID_LENGTH: usize = 32;

    asr::print_message(&format!("find_reelbugs: begin"));

    let p_entries = mem.deref::<Address64, _>(&pd.collectables_entries).ok()?;

    let len_entries = mem.process.read::<i32>(p_entries + 0x18).ok()?;

    let mut reelbugs = 0;

    for i in 0..len_entries {
        let Some(p_string) = mem
            .process
            .read::<Address64>(p_entries + COLLECTABLE_KEY_OFFSET + COLLECTABLE_ENTRY_STRIDE * i)
            .ok()
        else {
            asr::print_message(&format!("find_reelbugs: failed reading p_string"));
            continue;
        };

        if p_string.is_null() {
            continue;
        }

        let Some(len_string) = mem
            .process
            .read::<i32>(p_string + mem.string_list_offsets.string_len)
            .ok()
        else {
            asr::print_message(&format!("find_reelbugs: failed reading string_len"));
            continue;
        };
        let len_string = len_string as usize;

        if !(8..=MAX_ITEM_ID_LENGTH).contains(&len_string) {
            continue;
        }

        let buf = &mut [0; MAX_ITEM_ID_LENGTH][..len_string];

        let Some(_) = mem
            .process
            .read_into_slice(p_string + mem.string_list_offsets.string_contents, buf)
            .ok()
        else {
            asr::print_message(&format!("find_reelbugs: failed reading string_contents"));
            continue;
        };

        if buf.starts_with(&utf16!("Reelbug ")) && !buf.starts_with(&utf16!("Reelbug Memento")) {
            reelbugs += 1;
        }
    }

    asr::print_message(&format!("find_reelbugs: {}", reelbugs));

    Some(reelbugs)
}

// --------------------------------------------------------

pub fn get_timer_state(_: Option<&Env>) -> Option<TimerState> {
    Some(asr::timer::state())
}

#[cfg(feature = "split-index")]
pub fn get_timer_current_split_index(_: Option<&Env>) -> Option<Option<u64>> {
    Some(asr::timer::current_split_index())
}

pub fn get_game_state(e: Option<&Env>) -> Option<i32> {
    e?.mem.deref(&e?.gm.game_state).ok()
}

pub fn get_health(e: Option<&Env>) -> Option<i32> {
    e?.mem.deref(&e?.pd.health).ok()
}

pub fn get_max_health_base(e: Option<&Env>) -> Option<i32> {
    e?.mem.deref(&e?.pd.max_health_base).ok()
}

pub fn get_heart_pieces(e: Option<&Env>) -> Option<i32> {
    e?.mem.deref(&e?.pd.heart_pieces).ok()
}

pub fn get_silk_max(e: Option<&Env>) -> Option<i32> {
    e?.mem.deref(&e?.pd.silk_max).ok()
}

pub fn get_silk_spool_parts(e: Option<&Env>) -> Option<i32> {
    e?.mem.deref(&e?.pd.silk_spool_parts).ok()
}

pub fn get_at_bench(e: Option<&Env>) -> Option<bool> {
    e?.mem.deref(&e?.pd.at_bench).ok()
}

pub fn get_is_maggoted(e: Option<&Env>) -> Option<bool> {
    e?.mem.deref(&e?.gm.hero_is_maggoted).ok()
}

pub fn get_respawn_scene(e: Option<&Env>) -> Option<String> {
    let Env { mem, pd, gm } = e?;
    if !is_game_state_non_menu(mem.deref(&gm.game_state).ok()?) {
        return None;
    }
    mem.read_string(&pd.respawn_scene)
}
