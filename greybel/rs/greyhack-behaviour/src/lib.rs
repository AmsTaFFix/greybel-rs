#[macro_use]
mod define_enum;
mod base;
mod computer;
mod economy;
mod guilds;
mod network;
mod npcs;
pub mod path;
mod player;

pub use base::clock::{
    MILLIS_PER_SECOND, SECONDS_PER_DAY, SECONDS_PER_HOUR, SECONDS_PER_MINUTE, START_DATE,
    TIME_SCALE, add_month, add_months, advance_ticks, calculate_time_after_ticks, date_parts,
    day_of_year, format_auto_patch_date, format_date, format_file_date, is_weekend, parse_date,
    to_world_seconds, try_parse_date,
};
pub use base::refusal::{Credential, NameKind, Refusal, RuleResult};
pub use base::rng::{ALPHANUMERIC, HEX_DIGITS, LOWERCASE_ALPHANUMERIC, Rng, hash_fnv1a_64};
pub use base::versions::{FIRST_VERSION, compare_versions, is_valid_version};
pub use base::words::{Gender, Word};
pub use base::world_seed::{WORLD_SECRET_LENGTH, WorldSeed};
pub use computer::apt::{
    APT_BINARY_FOLDER, APT_CACHE_NAME, APT_CACHE_PATH, APT_FOLDER, APT_LIBRARY_FOLDER,
    APT_PACKAGE_SIZE, APT_SOURCES_PATH, AptSource, DEFAULT_REPOSITORY, DEFAULT_REPOSITORY_PORT,
    OFFICIAL_OMISSIONS, OFFICIAL_SERVER, default_apt_install_folder, format_apt_sources,
    parse_apt_official, parse_apt_sources,
};
pub use computer::computers::{
    CLOCK_PROGRAM_NAME, CLOCK_PROGRAM_PATH, DeviceKind, FIRST_SPAWN_PID, FLOOD_REBOOT_MINUTES,
    MAX_LAUNCH_DEPTH, MAX_PROCESS_NAME, MAX_TERMINALS, MAX_USERS, PROCESS_RAM_MB, PROTECTED_PIDS,
    REBOOT_MINUTES, RESERVED_PROCESS_NAMES, SAFE_MODE_TERMINAL, SAFE_MODE_TERMINAL_RAM_MB,
    SESSION_PROCESS, SYSTEM_PROCESSES, calculate_process_memory_percent, calculate_reboot_seconds,
    check_process_name, derive_session_pid, is_system_process,
};
pub use computer::credentials::{
    AccountRefusal, CredentialError, GUEST_USER, MAX_CREDENTIAL, MAX_CTF_PASSWORD,
    MAX_DEBUG_LOGIN_ATTEMPTS, MAX_WALLET_CREDENTIAL, ROOT_USER, check_account_capacity,
    check_account_name, check_ctf_password, check_new_group, check_new_subwallet, check_new_user,
    check_new_wallet, check_password, check_wallet_password, format_passwd_content, hash_password,
    validate_credential, validate_wallet_credential, verify_password,
};
pub use computer::debug_library::{
    calculate_auto_patch_time, error_lines_match, fixed_payload_user, has_active_patch,
    is_rumor_time,
};
pub use computer::filesystem::file_data::FileData;
pub use computer::filesystem::kinds::{Command, FileKind};
pub use computer::filesystem::limits::{
    BYTES_PER_MB, MAX_CONTENT, MAX_FILES, MAX_FILES_PER_FOLDER, MAX_IMPORTED_CODE, MAX_NAME,
    MAX_SYMLINKS, METADATA_SIZE, calculate_file_size_mb, calculate_stored_file_size_mb,
    check_content, check_file_name, check_folder_name, check_new_name, check_target_name,
};
pub use computer::filesystem::paths::{
    BASH_PATH, DOWNLOADS_PATH, PASSWD_FOLDER, PASSWD_FOLDER_PERMISSIONS, PASSWD_NAME, PASSWD_PATH,
    WEBSITE_PATH, bank_config_path, create_home_folders, mail_config_path,
};
pub use computer::filesystem::timestamps::{derive_template_timestamp, hash_timestamp};
pub use computer::firewall::{FirewallRule, has_firewall_permission};
pub use computer::hardware::{GpuFault, HardwareKind, check_gpu, generate_interface_names};
pub use computer::imports::{
    Import, ImportedCodeTooLarge, UnclosedImport, inline_imports, parse_import_paths,
};
pub use computer::libraries::{
    KERNEL_ROUTER_PATH, LIBRARY_FOLDER, LibraryClass, LibraryKind, LibraryRole, Requirement,
    Reward, to_library_path,
};
pub use computer::library_versions::{
    LIBRARY_CHECK_MILLIS, MAX_GENERATED_ZONES, MAX_SAVED_LIBRARIES, MAX_WEAKNESS_USES,
    MAX_ZONE_PATCHES, calculate_library_check_seconds, calculate_replacement_zone_count,
    count_saved_versions_to_prune, has_max_uses, has_max_zone_patches, increment_use_count,
    increment_version,
};
pub use computer::permissions::{FileOwnership, Permission, PermissionSet, Principal};
pub use computer::smart_appliance::SmartApplianceSettings;
pub use computer::ssh::{
    SSH_SCRIPT_FOLDER, SSH_SCRIPT_PARAM, SSHD_CONFIG_PATH, parse_end_result, strip_end_marker,
};
pub use computer::startup::{ROUTER_STARTUP_FILES, STARTUP_FILES, StartupContent, StartupRole};
pub use computer::system_log::{
    LogAction, LogEntry, MAX_LOG_ENTRIES, SYSTEM_LOG_FOLDER, SYSTEM_LOG_FOLDER_PERMISSIONS,
    SYSTEM_LOG_NAME, SYSTEM_LOG_PATH, SYSTEM_LOG_PERMISSIONS, SystemLog, derive_player_net_id,
    derive_token_trace,
};
pub use define_enum::UnknownCode;
pub use economy::blockchain::{
    COUPON_VALUE, GAME_ACCOUNT, INITIAL_COUPONS, MAX_BANK_TRANSACTIONS, PRICE_HISTORY_LIMIT, Side,
    TRANSFER_FEE_PERCENT, calculate_coupon_cost, calculate_hash_power, calculate_order_book_price,
    calculate_pending_trade_price, calculate_transfer_fee, cap_round_reward,
    is_admin_payment_complete, is_payment_complete, pick_by_power, pick_machine, to_cycle_seconds,
};
pub use economy::coin_limits::{CoinLimit, MAX_COINS, MAX_CYCLE_HOURS};
pub use economy::exploit_shop::{
    ExploitPart, ExploitSpec, calculate_exploit_price, exploit_part_choices,
    format_exploit_file_name, generate_exploit_description, generate_exploit_source,
    generate_unique_exploit_name,
};
pub use economy::market::{
    MAX_BALANCE, MAX_ORDER_COINS, MAX_ORDER_PRICE, MIN_TRANSFER_AMOUNT, NetworkEffect,
    RENTAL_ADMIN_PRICE, RENTAL_COMPUTER_PRICE, RENTAL_HUB_PRICE, RENTAL_ROUTER_PRICE,
    RENTAL_SWITCH_PRICE, RentalDeviceTable, SubscriptionKind, calculate_net_speed_price,
    calculate_rental_price, calculate_rental_price_without_admin, cap_balance, check_order,
    clamp_balance, is_valid_transfer_amount,
};
pub use economy::shop_items::{HACK_SHOP_LIBRARIES, create_detail_key, shop_programs};
pub use guilds::ownership::{
    ADMIN_ABSENCE_DAILY_RECOVERY_PERCENT, ADMIN_ABSENCE_PENALTY_PERCENT, CROWN_QUALIFICATION_DAYS,
    CROWN_SHIELD_PRICE, DDOS_LEADERBOARD_FACTOR, DDOS_LEADERBOARD_PENALTY_HOURS,
    DDOS_LEADERBOARD_PENALTY_SECONDS, MAJORITY_PERCENT, add_days,
    calculate_effective_max_admin_restore_disabled_companies,
    calculate_effective_max_invested_companies, calculate_exp_after_member_exit,
    calculate_leaderboard_points, calculate_max_admin_restore_companies_for_level,
    calculate_max_admin_restore_companies_for_perks, calculate_max_invested_companies_for_level,
    calculate_max_invested_companies_for_perks, calculate_next_day, calculate_reputation_level,
    derive_default_company_seed, find_majority_owner, generate_company_share_price,
    is_listed_on_stock_market, max_share_price, max_stocks,
};
pub use guilds::ranked_company::{
    RankedCompany, calculate_company_weight, calculate_guild_points, order_companies,
};
pub use guilds::ranked_guild::{RankedGuild, find_crown_leader, sort_leaderboard};
pub use guilds::traces::{
    ACTIVE_TRACE_SECONDS, MAX_PASSIVE_TRACES, MAX_STRIKES, PASSIVE_BASE_MS, PASSIVE_BOUNCE_MS,
    PASSIVE_NEXT_ADMIN_MS, PassiveStage, StrikeCount, add_strike, calculate_active_trace_end,
    calculate_active_trace_seconds, calculate_passive_trace_delay_ms, has_admin_requeue_capacity,
    is_trace_trigger,
};
pub use network::address::{
    LOCAL_RANGES, NO_ADDRESS, create_main_router_address, is_group_reserved_ip, is_lan_ip,
    is_public_ip, is_reserved_ip, is_same_subnet, is_valid_ip, is_valid_lan_ip,
    is_valid_unreserved_ip, iterate_lan_hosts,
};
pub use network::connections::{FORBIDDEN_PARAM_TOKENS, find_forbidden_param_token};
pub use network::domains::{
    LetterTableSet, ROUTER_NODE_LABEL, TOP_LEVEL_DOMAINS, WEB_PREFIX, clean_domain_name,
    decode_unique_name, generate_network_domain, generate_web_domain,
};
pub use network::generation::{DeviceDraw, NPCS_PER_NETWORK, select_admin_candidates};
pub use network::lan::{Lan, LanFailure, LanNode, LanNodeId, LanPort, is_device};
pub use network::networks::{
    DEFAULT_NET_SPEED, KERNEL_ROUTER, MAX_NETWORK_COMPUTERS, NET_SPEEDS, NetworkKind,
    calculate_flood_reboot_threshold, calculate_map_distance, calculate_position_for_ip,
    derive_kind_for_ip, primary_services,
};
pub use network::services::{
    COMPUTER_SERVICES, MAX_REVERSE_SHELLS_PER_PORT, ROUTER_PORT, SYSTEM_SERVICE_DAEMONS, ServiceId,
};
pub use network::traffic::{
    ACCIDENT_COOLDOWN_SECONDS, decode_license_plate_address, generate_license_plate,
    normalize_license_plate,
};
pub use network::wifi::{
    WIFI_RANGE, calculate_required_acks, calculate_signal_strength, calculate_wifi_power,
    collect_acks,
};
pub use npcs::admin_absence::{AdminAbsence, record_admin_absence};
pub use npcs::admin_arrival::{AdminArrival, resolve_admin_arrival};
pub use npcs::alarm_config::AlarmConfig;
pub use npcs::company_align::CompanyAlign;
pub use npcs::job_role::JobRole;
pub use npcs::lateness::{
    HIRED_RECENTLY_DAYS, LATE_STRIKES_TO_FIRE, Lateness, is_recent_hire, requires_dismissal,
};
pub use npcs::mail::{
    DEFAULT_MAIL_DOMAIN, MAIL_PREVIEW, MAX_MAIL_ADDRESS, MAX_MAIL_MESSAGE, MAX_MAIL_SUBJECT,
    META_MAIL_COOLDOWN, check_mail, create_npc_mail_address,
};
pub use npcs::network_admin::NetworkAdmin;
pub use npcs::npc_roles::{assign_role, draw_plate};
pub use npcs::npc_schedule::{
    COMMUTE_SECONDS, DEATH_DELAY_SECONDS, FORCED_LOGIN_SECONDS, NpcSchedule,
};
pub use npcs::work_performance::{WorkPerformance, calculate_average_work_performance};
pub use player::ctf::{
    MARK_RANGE, calculate_creator_reward, calculate_creator_score, calculate_player_reward,
    calculate_quality_score, round_even,
};
pub use player::mission_groups::{
    GROUP_COUNT, MIN_ZERO_DAY_GROUP, MissionKind, draw_group_for_mission, find_ip_group,
    select_mission_for_group,
};
