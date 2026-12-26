use super::Platform;
use crate::game::{is_relevant, RawValue};
use std::{ffi::OsString, mem::size_of, os::windows::ffi::OsStringExt, path::PathBuf, time::Duration};
use windows_sys::Win32::{
    Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
        },
        SystemInformation::{ComputerNamePhysicalDnsHostname, GetComputerNameExW, GetTickCount},
        Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION},
    },
    UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
};
use winreg::{
    enums::{HKEY_CURRENT_USER, REG_BINARY, REG_DWORD, REG_SZ},
    RegKey, RegValue,
};

const GAME_PROCESS: &str = "BongoCat.exe";
const GAME_DATA_FOLDER: &str = "BongoCat_Data";
const STEAM_PROCESS: &str = r"Software\Valve\Steam\ActiveProcess";
const GAME_SETTINGS: &str = r"Software\Irox Games\BongoCat";

pub struct System;

impl Platform for System {
    fn game_running(&self) -> bool {
        // SAFETY: the entry's size is set as the API requires, and the handle is closed below.
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE {
                return false;
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            let mut found = false;
            let mut more = Process32FirstW(snapshot, &mut entry) != 0;
            while more && !found {
                let length = entry.szExeFile.iter().position(|&unit| unit == 0).unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..length]);
                found = name.eq_ignore_ascii_case(GAME_PROCESS) && is_steam_game(entry.th32ProcessID);
                more = Process32NextW(snapshot, &mut entry) != 0;
            }
            CloseHandle(snapshot);
            found
        }
    }

    fn steam_account(&self) -> Option<u32> {
        let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(STEAM_PROCESS).ok()?;
        // Steam writes 0 when nobody is signed in.
        key.get_value::<u32, _>("ActiveUser").ok().filter(|&account| account != 0)
    }

    fn idle_for(&self) -> Duration {
        let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        // SAFETY: the structure's size is set as the API requires.
        let milliseconds = unsafe {
            if GetLastInputInfo(&mut info) == 0 {
                return Duration::ZERO;
            }
            GetTickCount().wrapping_sub(info.dwTime)
        };
        Duration::from_millis(milliseconds.into())
    }

    fn computer_name(&self) -> Option<String> {
        let mut name = [0u16; 256];
        let mut length = name.len() as u32;
        // SAFETY: the buffer and its length match.
        let read = unsafe { GetComputerNameExW(ComputerNamePhysicalDnsHostname, name.as_mut_ptr(), &mut length) != 0 };
        let name = String::from_utf16_lossy(name.get(..length as usize)?);
        (read && !name.is_empty()).then_some(name)
    }

    fn game_settings(&self) -> Option<Vec<(String, RawValue)>> {
        let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(GAME_SETTINGS).ok()?;
        Some(
            key.enum_values()
                .flatten()
                .filter(|(name, _)| is_relevant(name))
                .filter_map(|(name, value)| Some((name, decode(&value)?)))
                .collect(),
        )
    }
}

/// Other apps share the name BongoCat.exe. The game has its Unity data folder beside it.
fn is_steam_game(process_id: u32) -> bool {
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    // SAFETY: the buffer and its length match, and the handle is closed before returning.
    let read = unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id);
        if process.is_null() {
            return true;
        }
        let read = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut length) != 0;
        CloseHandle(process);
        read
    };
    !read || PathBuf::from(OsString::from_wide(&path[..length as usize])).with_file_name(GAME_DATA_FOLDER).is_dir()
}

fn decode(value: &RegValue) -> Option<RawValue> {
    match value.vtype {
        REG_DWORD => Some(RawValue::Number(u32::from_le_bytes(value.bytes.get(..4)?.try_into().ok()?))),
        // Unity stores text as UTF-8 bytes that end in zero.
        REG_BINARY => {
            let text = value.bytes.split(|&byte| byte == 0).next()?;
            Some(RawValue::Text(String::from_utf8(text.to_vec()).ok()?))
        }
        REG_SZ => winreg::types::FromRegValue::from_reg_value(value).ok().map(RawValue::Text),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_windows_without_failing() {
        assert!(!System.game_running());
        assert!(System.computer_name().is_some_and(|name| !name.contains('\0')));
        assert!(System.idle_for() < Duration::from_secs(60 * 60 * 24 * 50));
    }

    #[test]
    fn reads_the_steam_account_from_the_registry() {
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(STEAM_PROCESS).unwrap();
        key.set_value("ActiveUser", &22202u32).unwrap();
        assert_eq!(System.steam_account(), Some(22202));
        key.set_value("ActiveUser", &0u32).unwrap();
        assert_eq!(System.steam_account(), None);
    }

    #[test]
    fn reads_game_settings_from_the_registry() {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = user.create_subkey(GAME_SETTINGS).unwrap();
        let bytes = |text: &str| RegValue { bytes: [text.as_bytes(), &[0]].concat().into(), vtype: REG_BINARY };
        key.set_raw_value("EQUIPPED_ITEMS_3_h3602947449", &bytes("[766,1613]")).unwrap();
        key.set_raw_value("LAST_LOBBY_h1", &bytes("secret")).unwrap();
        key.set_value("Favorite_599_h1", &1u32).unwrap();
        let settings = System.game_settings().unwrap();
        assert_eq!(settings.len(), 2);
        let state = crate::game::parse(&settings).unwrap();
        assert_eq!((state.equipped, state.favorites), (vec![766, 1613], vec![599]));
        user.delete_subkey_all(r"Software\Irox Games").unwrap();
    }
}
