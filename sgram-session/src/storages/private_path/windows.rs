use std::fs::{File, OpenOptions};
use std::io;
use std::mem::{offset_of, size_of};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{ERROR_SUCCESS, LocalFree};
use windows_sys::Win32::Security::Authorization::{GetSecurityInfo, SE_FILE_OBJECT};
use windows_sys::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACCESS_ALLOWED_OBJECT_ACE, ACE_HEADER, ACE_INHERITED_OBJECT_TYPE_PRESENT,
    ACE_OBJECT_TYPE_PRESENT, DACL_SECURITY_INFORMATION, EqualSid, GetAce, GetTokenInformation,
    IsValidAcl, IsValidSid, IsWellKnownSid, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    SECURITY_MAX_SID_SIZE, SID, TOKEN_QUERY, TOKEN_USER, TokenUser, WinBuiltinAdministratorsSid,
    WinLocalSystemSid,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_READ_ATTRIBUTES, READ_CONTROL,
};
use windows_sys::Win32::System::SystemServices::{
    ACCESS_ALLOWED_ACE_TYPE, ACCESS_ALLOWED_CALLBACK_ACE_TYPE,
    ACCESS_ALLOWED_CALLBACK_OBJECT_ACE_TYPE, ACCESS_ALLOWED_OBJECT_ACE_TYPE,
    ACCESS_DENIED_ACE_TYPE, ACCESS_DENIED_CALLBACK_ACE_TYPE,
    ACCESS_DENIED_CALLBACK_OBJECT_ACE_TYPE, ACCESS_DENIED_OBJECT_ACE_TYPE,
};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, GetCurrentProcess, OpenProcessToken,
};

struct SecurityDescriptor(PSECURITY_DESCRIPTOR);

impl Drop for SecurityDescriptor {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: GetSecurityInfo allocated this descriptor with LocalAlloc.
            unsafe { LocalFree(self.0) };
        }
    }
}

#[repr(C)]
struct TokenUserBuffer {
    user: TOKEN_USER,
    sid: [u8; SECURITY_MAX_SID_SIZE as usize],
}

pub(super) fn prepare(path: &Path, parent: &Path) -> io::Result<()> {
    let open = |path: &Path| {
        OpenOptions::new()
            .access_mode(READ_CONTROL | FILE_READ_ATTRIBUTES)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)
    };
    let open_pair = || -> io::Result<_> { Ok((open(parent)?, open(path)?)) };
    let (dir, file) = match open_pair() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            create(path)?;
            open_pair()?
        }
        result => result?,
    };
    let mut token = null_mut();
    // SAFETY: GetCurrentProcess returns a pseudo handle and token is writable.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: OpenProcessToken returned an owned handle.
    let token = unsafe { OwnedHandle::from_raw_handle(token) };
    let mut user = TokenUserBuffer {
        user: TOKEN_USER::default(),
        sid: [0; SECURITY_MAX_SID_SIZE as usize],
    };
    let mut len = 0;
    // SAFETY: The aligned buffer holds TOKEN_USER and the largest supported SID.
    if unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            (&mut user as *mut TokenUserBuffer).cast(),
            size_of::<TokenUserBuffer>() as u32,
            &mut len,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    // The SID returned with TOKEN_USER points into `user`, alive for both checks.
    check(&dir, true, user.user.User.Sid)?;
    check(&file, false, user.user.User.Sid)
}

fn check(file: &File, directory: bool, user: PSID) -> io::Result<()> {
    let meta = file.metadata()?;
    if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || (directory && !meta.is_dir())
        || (!directory && !meta.is_file())
    {
        return Err(private_required());
    }
    let mut descriptor = null_mut();
    let mut owner = null_mut();
    let mut dacl = null_mut();
    // SAFETY: file is open with READ_CONTROL. All non-null output pointers are writable.
    let result = unsafe {
        GetSecurityInfo(
            file.as_raw_handle(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            &mut dacl,
            null_mut(),
            &mut descriptor,
        )
    };
    if result != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(result as i32));
    }
    let _descriptor = SecurityDescriptor(descriptor);
    // SAFETY: Windows returned owner and DACL within the live security descriptor.
    if dacl.is_null() || unsafe { IsValidAcl(dacl) == 0 || !allowed_sid(owner, user) } {
        return Err(private_required());
    }
    // SAFETY: dacl is non-null and valid. The descriptor owns the ACL and ACEs.
    for index in 0..unsafe { (*dacl).AceCount } {
        let mut ace = null_mut();
        // SAFETY: index is within the validated ACL and ace is a writable out pointer.
        if unsafe { GetAce(dacl, u32::from(index), &mut ace) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: GetAce returned an entry in the validated ACL. Validate the SID bounds before use.
        unsafe { check_ace(ace.cast(), user) }?;
    }
    Ok(())
}

// SAFETY: ace must belong to a validated ACL and user must come from a live TOKEN_USER buffer.
unsafe fn check_ace(ace: *const ACE_HEADER, user: PSID) -> io::Result<()> {
    let header = unsafe { &*ace };
    let len = usize::from(header.AceSize);
    let bytes = ace.cast::<u8>();
    let sid_offset = match u32::from(header.AceType) {
        ACCESS_DENIED_ACE_TYPE
        | ACCESS_DENIED_CALLBACK_ACE_TYPE
        | ACCESS_DENIED_OBJECT_ACE_TYPE
        | ACCESS_DENIED_CALLBACK_OBJECT_ACE_TYPE => return Ok(()),
        ACCESS_ALLOWED_ACE_TYPE | ACCESS_ALLOWED_CALLBACK_ACE_TYPE => {
            offset_of!(ACCESS_ALLOWED_ACE, SidStart)
        }
        ACCESS_ALLOWED_OBJECT_ACE_TYPE | ACCESS_ALLOWED_CALLBACK_OBJECT_ACE_TYPE => {
            let first_guid = offset_of!(ACCESS_ALLOWED_OBJECT_ACE, ObjectType);
            if len < first_guid {
                return Err(private_required());
            }
            let flags = unsafe {
                bytes
                    .add(offset_of!(ACCESS_ALLOWED_OBJECT_ACE, Flags))
                    .cast::<u32>()
                    .read_unaligned()
            };
            let guid_flags = ACE_OBJECT_TYPE_PRESENT | ACE_INHERITED_OBJECT_TYPE_PRESENT;
            if flags & !guid_flags != 0 {
                return Err(private_required());
            }
            first_guid + flags.count_ones() as usize * size_of::<windows_sys::core::GUID>()
        }
        _ => return Err(private_required()),
    };
    let sid_header = offset_of!(SID, SubAuthority);
    if len < sid_offset + sid_header {
        return Err(private_required());
    }
    let sid = unsafe { bytes.add(sid_offset) };
    let count = unsafe { *sid.add(offset_of!(SID, SubAuthorityCount)) };
    if len < sid_offset + sid_header + usize::from(count) * size_of::<u32>()
        || !unsafe { allowed_sid(sid.cast_mut().cast(), user) }
    {
        return Err(private_required());
    }
    Ok(())
}

// SAFETY: Non-null inputs refer to SIDs inside live Win32 buffers with checked bounds.
unsafe fn allowed_sid(sid: PSID, user: PSID) -> bool {
    !sid.is_null()
        && unsafe {
            IsValidSid(sid) != 0
                && (EqualSid(sid, user) != 0
                    || IsWellKnownSid(sid, WinLocalSystemSid) != 0
                    || IsWellKnownSid(sid, WinBuiltinAdministratorsSid) != 0)
        }
}

// New paths reuse the existing PowerShell ACL provisioning. Existing sessions use Win32 only.
fn create(path: &Path) -> io::Result<()> {
    let shell = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("SystemRoot is unavailable"))?
        .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let result = Command::new(shell)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("../private_path.ps1"),
        ])
        .env("SGRAM_PRIVATE_PATH", path)
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;
    if !result.status.success() {
        return Err(private_required());
    }
    Ok(())
}

fn private_required() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "session requires a private directory and file; use the default location or restrict the explicit path ACL",
    )
}
