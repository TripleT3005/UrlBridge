use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::Path;
use std::ptr::{self, NonNull};

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_SUCCESS, GetLastError, INVALID_HANDLE_VALUE, LocalFree,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, GetNamedSecurityInfoW, SE_FILE_OBJECT,
};
use windows_sys::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, DACL_SECURITY_INFORMATION, GetAce,
    OWNER_SECURITY_INFORMATION, PSID,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_DIRECTORY, FILE_FLAG_BACKUP_SEMANTICS, FILE_NAME_NORMALIZED,
    FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, GetDriveTypeW,
    GetFileAttributesW, GetFinalPathNameByHandleW, INVALID_FILE_ATTRIBUTES, OPEN_EXISTING,
    VOLUME_NAME_DOS,
};
use windows_sys::Win32::System::SystemInformation::{
    COMPUTER_NAME_FORMAT, ComputerNamePhysicalDnsFullyQualified, ComputerNamePhysicalDnsHostname,
    ComputerNamePhysicalNetBIOS, GetComputerNameExW,
};

use crate::wide::{from_wide_pointer, to_wide};

// Constants
const TRUSTED_SIDS: &[&str] = &[
    "S-1-5-18",
    "S-1-5-32-544",
    "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464",
];
const DRIVE_NO_ROOT_DIR: u32 = 1;
const DRIVE_FIXED: u32 = 3;
const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;
const DENIED_ACE_TYPES: &[u8] = &[1, 6, 10, 12];
const INHERIT_ONLY_ACE: u8 = 0x08;
const FILE_WRITE_DATA: u32 = 0x0002;
const FILE_APPEND_DATA: u32 = 0x0004;
const FILE_DELETE_CHILD: u32 = 0x0040;
const DELETE: u32 = 0x0001_0000;
const WRITE_DAC: u32 = 0x0004_0000;
const WRITE_OWNER: u32 = 0x0008_0000;
const GENERIC_ALL: u32 = 0x1000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;
const TAKEOVER_RIGHTS: u32 =
    FILE_DELETE_CHILD | DELETE | WRITE_DAC | WRITE_OWNER | GENERIC_ALL | GENERIC_WRITE;
const CONTENT_RIGHTS: u32 = FILE_WRITE_DATA | FILE_APPEND_DATA;

// Roles
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    File,
    Folder,
    Ancestor,
}

impl Role {
    fn forbidden_rights(self) -> u32 {
        match self {
            Self::File | Self::Folder => TAKEOVER_RIGHTS | CONTENT_RIGHTS,
            Self::Ancestor => TAKEOVER_RIGHTS,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Entry {
    kind: u8,
    flags: u8,
    mask: u32,
    sid: String,
}

#[derive(Debug, PartialEq, Eq)]
struct Descriptor {
    owner: String,
    entries: Option<Vec<Entry>>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Problem {
    Missing(String),
    Unsafe(String),
}

impl Problem {
    pub fn english(&self) -> String {
        match self {
            Self::Missing(path) => not_found(path),
            Self::Unsafe(message) => message.clone(),
        }
    }
}

// Checks
// Both the written path and the real one behind junctions and symbolic links are checked:
// the folders of either could otherwise be swapped unnoticed.
pub fn check_file(path: &str) -> Result<(), String> {
    check_exists(path)?;
    check_path(path)?;
    let resolved = final_path(path)?;
    if !resolved.eq_ignore_ascii_case(path) {
        check_path(&resolved)
            .map_err(|problem| format!("{path} leads to {resolved}. {problem}"))?;
    }
    Ok(())
}

fn check_path(path: &str) -> Result<(), String> {
    let mut role = Role::File;
    for current in Path::new(path).ancestors() {
        let Some(current) = current.to_str().filter(|text| !text.is_empty()) else {
            break;
        };
        let descriptor = read_descriptor(current).map_err(|code| {
            format!("The permissions of {current} cannot be read (error {code}).")
        })?;
        if let Some(problem) = evaluate(role, &descriptor) {
            return Err(format!("{current} {problem}."));
        }
        role = match role {
            Role::File => Role::Folder,
            Role::Folder | Role::Ancestor => Role::Ancestor,
        };
    }
    Ok(())
}

pub fn check_local_program(path: &str) -> Result<(), Problem> {
    check_fixed_drive(path)?;
    check_present(path)?;
    let resolved = final_path(path).map_err(Problem::Unsafe)?;
    check_fixed_drive(&resolved)?;
    check_file(path).map_err(Problem::Unsafe)
}

fn check_fixed_drive(path: &str) -> Result<(), Problem> {
    let root: String = path.chars().take(3).collect();
    match unsafe { GetDriveTypeW(to_wide(&root).as_ptr()) } {
        DRIVE_FIXED => Ok(()),
        DRIVE_NO_ROOT_DIR => Err(Problem::Missing(path.to_owned())),
        _ => Err(Problem::Unsafe(format!(
            "{root} is not a local fixed drive. Use a UNC path (\\\\server\\share\\...) for programs on the network."
        ))),
    }
}

pub fn check_network_program(path: &str) -> Result<(), Problem> {
    check_share(path)?;
    check_present(path)
}

// Only looks at the path: unlike check_network_program, it does not connect to the server.
pub fn check_share(path: &str) -> Result<(), Problem> {
    let server = share_server(path);
    if is_loopback_name(server) || is_this_computer(server) {
        return Err(Problem::Unsafe(format!(
            "{path} is a share on this computer. Use the local path (C:\\...) so that its permissions are checked."
        )));
    }
    Ok(())
}

// Share servers
fn share_server(path: &str) -> &str {
    let server = path
        .strip_prefix(r"\\")
        .and_then(|rest| rest.split('\\').next())
        .unwrap_or_default();
    // WebDAV shares append the port or SSL to the server: \\server@SSL@8443\share
    server.split('@').next().unwrap_or_default()
}

fn is_loopback_name(server: &str) -> bool {
    let server = server.to_ascii_lowercase();
    if server == "localhost" || server.ends_with(".localhost") {
        return true;
    }
    // Windows writes IPv6 addresses in UNC paths as 0--1.ipv6-literal.net, with "s" before a zone.
    if let Some(literal) = server.strip_suffix(".ipv6-literal.net") {
        let literal = literal.replace('-', ":");
        let address = literal.split('s').next().unwrap_or_default();
        return address.parse::<Ipv6Addr>().is_ok_and(|address| {
            address.is_loopback()
                || address.is_unspecified()
                || address.to_ipv4_mapped().is_some_and(is_loopback_ipv4)
        });
    }
    numeric_ipv4(&server).is_some_and(is_loopback_ipv4)
}

fn is_loopback_ipv4(address: Ipv4Addr) -> bool {
    address.is_loopback() || address.is_unspecified()
}

// Windows also resolves the short forms of inet_aton, such as 127.1 or 2130706433.
fn numeric_ipv4(text: &str) -> Option<Ipv4Addr> {
    let parts: Vec<u32> = text.split('.').map(numeric_part).collect::<Option<_>>()?;
    let (last, leading) = parts.split_last()?;
    if leading.len() > 3 || leading.iter().any(|&part| part > 255) {
        return None;
    }
    let width = 32 - 8 * u32::try_from(leading.len()).ok()?;
    if width < 32 && last >> width != 0 {
        return None;
    }
    let address = leading
        .iter()
        .zip([24, 16, 8])
        .fold(*last, |address, (part, shift)| address | part << shift);
    Some(Ipv4Addr::from(address))
}

fn numeric_part(text: &str) -> Option<u32> {
    if text.is_empty() || text.starts_with('+') {
        return None;
    }
    if let Some(hex) = text.strip_prefix("0x") {
        u32::from_str_radix(hex, 16).ok()
    } else if let Some(octal) = text.strip_prefix('0').filter(|rest| !rest.is_empty()) {
        u32::from_str_radix(octal, 8).ok()
    } else {
        text.parse().ok()
    }
}

fn is_this_computer(server: &str) -> bool {
    [
        ComputerNamePhysicalNetBIOS,
        ComputerNamePhysicalDnsHostname,
        ComputerNamePhysicalDnsFullyQualified,
    ]
    .into_iter()
    .filter_map(computer_name)
    .any(|name| name.eq_ignore_ascii_case(server))
}

fn check_present(path: &str) -> Result<(), Problem> {
    let attributes = unsafe { GetFileAttributesW(to_wide(path).as_ptr()) };
    if attributes == INVALID_FILE_ATTRIBUTES {
        return Err(Problem::Missing(path.to_owned()));
    }
    if attributes & FILE_ATTRIBUTE_DIRECTORY != 0 {
        return Err(Problem::Unsafe(format!("{path} is a folder, not a file.")));
    }
    Ok(())
}

fn check_exists(path: &str) -> Result<(), String> {
    check_present(path).map_err(|problem| problem.english())
}

fn not_found(path: &str) -> String {
    format!("{path} was not found or cannot be accessed.")
}

fn evaluate(role: Role, descriptor: &Descriptor) -> Option<String> {
    if !is_trusted(&descriptor.owner) {
        return Some(format!(
            "is owned by {}, not by SYSTEM, Administrators or TrustedInstaller",
            descriptor.owner
        ));
    }
    let Some(entries) = &descriptor.entries else {
        return Some("has no access control list and can be modified by everyone".to_owned());
    };
    for entry in entries {
        if DENIED_ACE_TYPES.contains(&entry.kind) || entry.flags & INHERIT_ONLY_ACE != 0 {
            continue;
        }
        if entry.kind != ACCESS_ALLOWED_ACE_TYPE {
            return Some(format!(
                "has an access control entry of the unsupported type {}",
                entry.kind
            ));
        }
        if entry.mask & role.forbidden_rights() != 0 && !is_trusted(&entry.sid) {
            return Some(format!(
                "can be modified by {} (access mask 0x{:08X})",
                entry.sid, entry.mask
            ));
        }
    }
    None
}

fn is_trusted(sid: &str) -> bool {
    TRUSTED_SIDS.contains(&sid)
}

// Windows
fn final_path(path: &str) -> Result<String, String> {
    let handle = unsafe {
        CreateFileW(
            to_wide(path).as_ptr(),
            FILE_READ_ATTRIBUTES,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        let code = unsafe { GetLastError() };
        return Err(format!(
            "The real location of {path} cannot be determined (error {code})."
        ));
    }
    let mut buffer = vec![0u16; 512];
    let read = loop {
        let capacity = u32::try_from(buffer.len()).unwrap_or(u32::MAX);
        let length = unsafe {
            GetFinalPathNameByHandleW(
                handle,
                buffer.as_mut_ptr(),
                capacity,
                FILE_NAME_NORMALIZED | VOLUME_NAME_DOS,
            )
        };
        let length = usize::try_from(length).unwrap_or(usize::MAX);
        if length == 0 {
            break Err(unsafe { GetLastError() });
        }
        if length < buffer.len() {
            break Ok(String::from_utf16_lossy(&buffer[..length]));
        }
        buffer.resize(length, 0);
    };
    unsafe {
        CloseHandle(handle);
    }
    let resolved = read.map_err(|code| {
        format!("The real location of {path} cannot be determined (error {code}).")
    })?;
    if let Some(share) = resolved.strip_prefix(r"\\?\UNC\") {
        return Err(format!(
            "{path} leads to the network share \\\\{share}. Use the UNC path instead."
        ));
    }
    resolved
        .strip_prefix(r"\\?\")
        .map(str::to_owned)
        .ok_or_else(|| format!("{path} leads to {resolved}, which is not on a drive."))
}

fn computer_name(format: COMPUTER_NAME_FORMAT) -> Option<String> {
    let mut length = 0;
    unsafe { GetComputerNameExW(format, ptr::null_mut(), &raw mut length) };
    let mut buffer = vec![0u16; usize::try_from(length).ok()?];
    if unsafe { GetComputerNameExW(format, buffer.as_mut_ptr(), &raw mut length) } == 0 {
        return None;
    }
    let name = String::from_utf16(buffer.get(..usize::try_from(length).ok()?)?).ok()?;
    Some(name).filter(|name| !name.is_empty())
}

fn read_descriptor(path: &str) -> Result<Descriptor, u32> {
    let mut owner: PSID = ptr::null_mut();
    let mut dacl: *mut ACL = ptr::null_mut();
    let mut descriptor = ptr::null_mut();
    let result = unsafe {
        GetNamedSecurityInfoW(
            to_wide(path).as_ptr(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &raw mut owner,
            ptr::null_mut(),
            &raw mut dacl,
            ptr::null_mut(),
            &raw mut descriptor,
        )
    };
    if result != ERROR_SUCCESS {
        return Err(result);
    }
    let read = (|| {
        let owner = sid_text(owner)?;
        let entries = NonNull::new(dacl).map(read_entries).transpose()?;
        Ok(Descriptor { owner, entries })
    })();
    unsafe {
        LocalFree(descriptor);
    }
    read
}

fn read_entries(dacl: NonNull<ACL>) -> Result<Vec<Entry>, u32> {
    const INVALID_ACL: u32 = 1336;
    let count = unsafe { dacl.read_unaligned() }.AceCount;
    let mut entries = Vec::with_capacity(usize::from(count));
    for index in 0..u32::from(count) {
        let mut ace = ptr::null_mut();
        if unsafe { GetAce(dacl.as_ptr(), index, &raw mut ace) } == 0 {
            return Err(INVALID_ACL);
        }
        let Some(ace) = NonNull::new(ace) else {
            return Err(INVALID_ACL);
        };
        let header = unsafe { ace.cast::<ACE_HEADER>().read_unaligned() };
        let (mask, sid) = if header.AceType == ACCESS_ALLOWED_ACE_TYPE {
            if usize::from(header.AceSize) < size_of::<ACCESS_ALLOWED_ACE>() {
                return Err(INVALID_ACL);
            }
            let allowed = ace.cast::<ACCESS_ALLOWED_ACE>().as_ptr();
            let mask = unsafe { (&raw const (*allowed).Mask).read_unaligned() };
            let sid = unsafe { &raw mut (*allowed).SidStart }.cast();
            (mask, sid_text(sid)?)
        } else {
            (0, String::new())
        };
        entries.push(Entry {
            kind: header.AceType,
            flags: header.AceFlags,
            mask,
            sid,
        });
    }
    Ok(entries)
}

fn sid_text(sid: PSID) -> Result<String, u32> {
    const INVALID_SID: u32 = 1337;
    if sid.is_null() {
        return Err(INVALID_SID);
    }
    let mut text = ptr::null_mut();
    if unsafe { ConvertSidToStringSidW(sid, &raw mut text) } == 0 || text.is_null() {
        return Err(INVALID_SID);
    }
    let result = unsafe { from_wide_pointer(text) };
    unsafe {
        LocalFree(text.cast());
    }
    Ok(result)
}

// Tests
#[cfg(test)]
mod tests {
    use super::*;

    const SYSTEM: &str = "S-1-5-18";
    const ADMINISTRATORS: &str = "S-1-5-32-544";
    const USERS: &str = "S-1-5-32-545";
    const AUTHENTICATED_USERS: &str = "S-1-5-11";
    const READ_EXECUTE: u32 = 0x0012_00A9;
    const MODIFY: u32 = 0x0013_01BF;
    const FULL: u32 = 0x001F_01FF;

    fn allow(sid: &str, mask: u32) -> Entry {
        Entry {
            kind: ACCESS_ALLOWED_ACE_TYPE,
            flags: 0,
            mask,
            sid: sid.to_owned(),
        }
    }

    fn descriptor(entries: Vec<Entry>) -> Descriptor {
        Descriptor {
            owner: ADMINISTRATORS.to_owned(),
            entries: Some(entries),
        }
    }

    fn standard() -> Vec<Entry> {
        vec![
            allow(SYSTEM, FULL),
            allow(ADMINISTRATORS, FULL),
            allow(USERS, READ_EXECUTE),
        ]
    }

    #[test]
    fn accepts_standard_permissions() {
        for role in [Role::File, Role::Folder, Role::Ancestor] {
            assert_eq!(evaluate(role, &descriptor(standard())), None);
        }
    }

    #[test]
    fn rejects_untrusted_owners() {
        let mut descriptor = descriptor(standard());
        descriptor.owner = "S-1-5-21-1-2-3-1001".to_owned();
        assert!(evaluate(Role::File, &descriptor).unwrap().contains("owned"));
    }

    #[test]
    fn rejects_a_missing_access_control_list() {
        let descriptor = Descriptor {
            owner: SYSTEM.to_owned(),
            entries: None,
        };
        assert!(evaluate(Role::File, &descriptor).is_some());
    }

    #[test]
    fn rejects_write_access_for_users() {
        for mask in [
            MODIFY,
            FULL,
            FILE_WRITE_DATA,
            FILE_APPEND_DATA,
            DELETE,
            WRITE_DAC,
            WRITE_OWNER,
            GENERIC_ALL,
            GENERIC_WRITE,
            FILE_DELETE_CHILD,
        ] {
            for role in [Role::File, Role::Folder] {
                let mut entries = standard();
                entries.push(allow(USERS, mask));
                assert!(
                    evaluate(role, &descriptor(entries)).is_some(),
                    "{role:?} {mask:#x}"
                );
            }
        }
    }

    #[test]
    fn allows_creating_folders_in_ancestors_only() {
        let mut entries = standard();
        entries.push(allow(AUTHENTICATED_USERS, FILE_APPEND_DATA));
        assert_eq!(evaluate(Role::Ancestor, &descriptor(entries)), None);
        for mask in [DELETE, FILE_DELETE_CHILD, WRITE_DAC, WRITE_OWNER, MODIFY] {
            let mut entries = standard();
            entries.push(allow(AUTHENTICATED_USERS, mask));
            assert!(
                evaluate(Role::Ancestor, &descriptor(entries)).is_some(),
                "{mask:#x}"
            );
        }
    }

    #[test]
    fn ignores_inherit_only_and_deny_entries() {
        let mut entries = standard();
        entries.push(Entry {
            flags: INHERIT_ONLY_ACE,
            ..allow(AUTHENTICATED_USERS, MODIFY)
        });
        entries.push(Entry {
            kind: 1,
            ..allow(USERS, FULL)
        });
        assert_eq!(evaluate(Role::Folder, &descriptor(entries)), None);
    }

    #[test]
    fn rejects_unsupported_entry_types() {
        let mut entries = standard();
        entries.push(Entry {
            kind: 9,
            ..allow(USERS, 0)
        });
        assert!(evaluate(Role::File, &descriptor(entries)).is_some());
    }

    #[test]
    fn accepts_windows_system_programs() {
        assert_eq!(check_file(r"C:\Windows\System32\mstsc.exe"), Ok(()));
        assert_eq!(
            check_local_program(r"C:\Windows\System32\mstsc.exe"),
            Ok(())
        );
    }

    #[test]
    fn rejects_files_in_the_temporary_folder() {
        let path = std::env::temp_dir().join(format!("urlbridge-test-{}.exe", std::process::id()));
        std::fs::write(&path, b"test").unwrap();
        let result = check_file(path.to_str().unwrap());
        std::fs::remove_file(&path).unwrap();
        assert!(result.is_err());
    }

    #[test]
    fn rejects_missing_files_and_folders() {
        assert!(check_file(r"C:\Windows\System32\urlbridge-missing.exe").is_err());
        assert!(check_file(r"C:\Windows\System32").is_err());
    }

    #[test]
    fn tells_missing_programs_from_unsafe_ones() {
        assert!(matches!(
            check_local_program(r"C:\Windows\System32\urlbridge-missing.exe"),
            Err(Problem::Missing(_))
        ));
        assert!(matches!(
            check_local_program(r"C:\urlbridge-missing\tool.exe"),
            Err(Problem::Missing(_))
        ));
        assert!(matches!(
            check_local_program(r"C:\Windows\System32"),
            Err(Problem::Unsafe(_))
        ));
        let path =
            std::env::temp_dir().join(format!("urlbridge-unsafe-{}.exe", std::process::id()));
        std::fs::write(&path, b"test").unwrap();
        let result = check_local_program(path.to_str().unwrap());
        std::fs::remove_file(&path).unwrap();
        assert!(matches!(result, Err(Problem::Unsafe(_))));
        assert!(matches!(
            check_network_program(r"\\urlbridge-missing.invalid\share\tool.exe"),
            Err(Problem::Missing(_))
        ));
    }

    #[test]
    fn checks_the_real_path_behind_junctions() {
        let junction =
            std::env::temp_dir().join(format!("urlbridge-junction-{}", std::process::id()));
        let created = std::process::Command::new("cmd.exe")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(&junction)
            .arg(r"C:\Windows\System32")
            .output()
            .unwrap();
        assert!(created.status.success(), "{created:?}");
        let program = junction.join("whoami.exe");
        let program = program.to_str().unwrap();
        let resolved = final_path(program);
        let checked = check_file(program);
        let local = check_local_program(program);
        std::fs::remove_dir(&junction).unwrap();

        assert!(
            resolved
                .as_deref()
                .is_ok_and(|path| path.eq_ignore_ascii_case(r"C:\Windows\System32\whoami.exe")),
            "{resolved:?}"
        );
        assert!(checked.is_err());
        assert!(matches!(local, Err(Problem::Unsafe(_))));
        assert_eq!(
            final_path(r"C:\Windows\System32\mstsc.exe").as_deref(),
            Ok(r"C:\Windows\System32\mstsc.exe")
        );
        assert!(final_path(r"C:\Windows\System32\urlbridge-missing.exe").is_err());
    }

    #[test]
    fn rejects_shares_on_this_computer() {
        for path in [
            r"\\localhost\C$\Windows\System32\whoami.exe",
            r"\\127.0.0.1\C$\Windows\System32\whoami.exe",
            r"\\LOCALHOST@SSL@8443\share\tool.exe",
        ] {
            assert!(
                matches!(check_network_program(path), Err(Problem::Unsafe(_))),
                "{path}"
            );
        }
        let names = [
            ComputerNamePhysicalNetBIOS,
            ComputerNamePhysicalDnsHostname,
            ComputerNamePhysicalDnsFullyQualified,
        ]
        .map(computer_name);
        for name in names.into_iter().flatten() {
            let path = format!(r"\\{}\share\tool.exe", name.to_lowercase());
            assert!(
                matches!(check_network_program(&path), Err(Problem::Unsafe(_))),
                "{path}"
            );
        }
    }

    #[test]
    fn recognizes_loopback_servers() {
        for server in [
            "localhost",
            "LocalHost",
            "app.localhost",
            "127.0.0.1",
            "127.255.1.2",
            "127.1",
            "127.256",
            "0x7f.1",
            "0177.0.0.1",
            "2130706433",
            "0.0.0.0",
            "0",
            "0--1.ipv6-literal.net",
            "0--1s4.ipv6-literal.net",
            "--1.ipv6-literal.net",
            "--.ipv6-literal.net",
            "--ffff-7f00-1.ipv6-literal.net",
        ] {
            assert!(is_loopback_name(server), "{server}");
        }
        for server in [
            "server",
            "files.example.com",
            "localhost-files",
            "10.0.0.1",
            "128.0.0.1",
            "127.0.0.256",
            "1.2.3.4.5",
            "+127.0.0.1",
            "fe80--1.ipv6-literal.net",
            "2001-db8--1.ipv6-literal.net",
            "",
        ] {
            assert!(!is_loopback_name(server), "{server}");
        }
        assert_eq!(share_server(r"\\files@SSL@8443\share\tool.exe"), "files");
        assert_eq!(share_server(r"\\files\share\tool.exe"), "files");
    }
}
