use crate::settings::{active, key, parse_id, plans};
use std::ptr::null_mut;
use windows_sys::{
    core::GUID,
    Win32::{Foundation::LocalFree, System::Power::*},
};

pub const ID: &str = "20b943e5-94ff-4239-a275-b544599cacb8";
pub const NAME: &str = "dusk";
const LEGACY_NAME: &str = "Efficient idle";
const MANAGED: GUID = GUID::from_u128(0x20b943e5_94ff_4239_a275_b544599cacb8);
const BALANCED: GUID = GUID::from_u128(0x381b4222_f694_41f0_9685_ff5bb260df2e);
const PROCESSOR: GUID = GUID::from_u128(0x54533251_82be_4824_96c1_47b60b740d00);
const SLEEP: GUID = GUID::from_u128(0x238c9fa8_0aad_41ed_83f4_97be242c8f20);
const STANDBY_IDLE: GUID = GUID::from_u128(0x29f6c1db_86da_48c5_9fdb_f2b67b1f44da);
const DISPLAY: GUID = GUID::from_u128(0x7516b95f_f776_4464_8c53_06167f40cc99);

const REQUIRED: &[(GUID, GUID, u32)] = &[
    (
        DISPLAY,
        GUID::from_u128(0x3c0bc021_c8a8_4e07_a973_6b14cbcb2b7e),
        60,
    ),
    (SLEEP, STANDBY_IDLE, 0),
    (
        PROCESSOR,
        GUID::from_u128(0x893dee8e_2bef_41e0_89c6_b55d0929964c),
        1,
    ),
    (
        PROCESSOR,
        GUID::from_u128(0xbc5038f7_23e0_4960_96da_33abaf5935ec),
        100,
    ),
];
const BOOST: GUID = GUID::from_u128(0xbe337238_0d82_4146_a960_4f3749d470c7);
const EFFICIENCY_CLASSES: [GUID; 3] = [
    GUID::from_u128(0x36687f9e_e3a5_4dbf_b1dc_15eb381c6863),
    GUID::from_u128(0x36687f9e_e3a5_4dbf_b1dc_15eb381c6864),
    GUID::from_u128(0x36687f9e_e3a5_4dbf_b1dc_15eb381c6865),
];

/// Rename an earlier "Efficient idle" dusk power plan to "dusk" seamlessly.
pub fn migrate_legacy_name() {
    let available = plans();
    if available
        .iter()
        .any(|(id, name)| id == ID && name == LEGACY_NAME)
    {
        let _ = write_plan_metadata();
    }
}

pub fn set_active_plan(id: &str) -> Result<(), String> {
    let guid = parse_id(id).ok_or_else(|| "Invalid power plan ID.".to_owned())?;
    let status = unsafe { PowerSetActiveScheme(null_mut(), &guid) };
    if status != 0 {
        return Err(format!(
            "Windows couldn't switch power plans (error {status})."
        ));
    }
    Ok(())
}

/// Read the active Windows power plan's AC sleep timeout in minutes (0 means sleep is Never).
pub fn active_sleep_timeout_minutes() -> Option<u32> {
    let current = active()?;
    let mut seconds = 0u32;
    let status =
        unsafe { PowerReadACValueIndex(null_mut(), &current, &SLEEP, &STANDBY_IDLE, &mut seconds) };
    if status != 0 {
        return None;
    }
    if seconds == 0 {
        Some(0)
    } else {
        Some(seconds.div_ceil(60).max(1))
    }
}

/// Disable AC automatic sleep on the currently active Windows power plan.
pub fn disable_active_sleep() -> Result<(), String> {
    let current =
        active().ok_or_else(|| "Couldn't read the active Windows power plan.".to_owned())?;
    let status = unsafe { PowerWriteACValueIndex(null_mut(), &current, &SLEEP, &STANDBY_IDLE, 0) };
    if status != 0 {
        return Err(format!(
            "Windows couldn't turn off automatic sleep (error {status})."
        ));
    }
    let _ = unsafe { PowerSetActiveScheme(null_mut(), &current) };
    Ok(())
}

pub fn install() -> Result<(), String> {
    let available = plans();
    if let Some((_, name)) = available.iter().find(|(id, _)| id == ID) {
        if name == NAME {
            return Ok(());
        }
        if name == LEGACY_NAME {
            return write_plan_metadata();
        }
        return Err("Another Windows plan is using the preset's ID.".into());
    }
    let source = if available.iter().any(|(id, _)| id == &key(&BALANCED)) {
        BALANCED
    } else {
        active().ok_or("Windows didn't provide a power plan to copy.")?
    };
    let mut id = MANAGED;
    let mut destination = &mut id as *mut GUID;
    let status = unsafe { PowerDuplicateScheme(null_mut(), &source, &mut destination) };
    if status != 0 {
        return Err(format!(
            "Windows couldn't create the plan (error {status})."
        ));
    }
    if !std::ptr::eq(destination, &id) && !destination.is_null() {
        unsafe {
            LocalFree(destination.cast());
        }
    }
    if let Err(error) = configure() {
        unsafe {
            PowerDeleteScheme(null_mut(), &MANAGED);
        }
        return Err(error);
    }
    Ok(())
}

fn configure() -> Result<(), String> {
    for (group, setting, value) in REQUIRED {
        let status =
            unsafe { PowerWriteACValueIndex(null_mut(), &MANAGED, group, setting, *value) };
        if status != 0 {
            return Err(format!(
                "Windows couldn't set an idle plan option (error {status})."
            ));
        }
    }
    // Some processors and Windows versions expose fewer efficiency classes.
    for (setting, value) in EFFICIENCY_CLASSES
        .into_iter()
        .map(|id| (id, 100))
        .chain([(BOOST, 0)])
    {
        let mut existing = 0;
        unsafe {
            if PowerReadACValueIndex(null_mut(), &MANAGED, &PROCESSOR, &setting, &mut existing) == 0
            {
                PowerWriteACValueIndex(null_mut(), &MANAGED, &PROCESSOR, &setting, value);
            }
        }
    }
    write_plan_metadata()
}

fn write_plan_metadata() -> Result<(), String> {
    let description =
        "Turns the display off after one minute on AC, keeps your PC awake and favors low idle power and cooler temperatures.";
    let (name, description) = (wide(NAME), wide(description));
    unsafe {
        let desc_status = PowerWriteDescription(
            null_mut(),
            &MANAGED,
            null_mut(),
            null_mut(),
            description.as_ptr().cast(),
            (description.len() * 2) as u32,
        );
        let name_status = PowerWriteFriendlyName(
            null_mut(),
            &MANAGED,
            null_mut(),
            null_mut(),
            name.as_ptr().cast(),
            (name.len() * 2) as u32,
        );
        if desc_status | name_status != 0 {
            return Err(format!(
                "Windows couldn't name the plan (error {}).",
                desc_status | name_status
            ));
        }
    }
    Ok(())
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
