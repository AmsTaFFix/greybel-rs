#![allow(unsafe_code)]

use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::{io, ptr};

use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, ERROR_SUCCESS, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, EXPLICIT_ACCESS_W, GRANT_ACCESS, GetNamedSecurityInfoW,
    NO_MULTIPLE_TRUSTEE, SE_FILE_OBJECT, SetEntriesInAclW, SetNamedSecurityInfoW, TRUSTEE_IS_SID,
    TRUSTEE_IS_WELL_KNOWN_GROUP, TRUSTEE_W,
};
use windows_sys::Win32::Security::Isolation::{
    CreateAppContainerProfile, DeriveAppContainerSidFromAppContainerName, GetAppContainerFolderPath,
};
use windows_sys::Win32::Security::{
    ACL, DACL_SECURITY_INFORMATION, FreeSid, PSECURITY_DESCRIPTOR, PSID,
    SUB_CONTAINERS_AND_OBJECTS_INHERIT,
};
use windows_sys::Win32::Storage::FileSystem::{FILE_GENERIC_EXECUTE, FILE_GENERIC_READ};
use windows_sys::Win32::System::Com::CoTaskMemFree;

use super::AppContainerChild;
use super::win32::{hresult_from_win32, length, wide};

/// The renderer's AppContainer profile, created on the first start.
pub struct Profile {
    pub sid: PSID,
}

impl Profile {
    pub fn open() -> io::Result<Self> {
        let name = wide(OsStr::new(AppContainerChild::PROFILE_NAME));
        let description = wide(OsStr::new(AppContainerChild::PROFILE_DESCRIPTION));
        let mut sid = ptr::null_mut();

        // SAFETY: the strings are NUL-terminated; the SID is freed on drop.
        let result = unsafe {
            CreateAppContainerProfile(
                name.as_ptr(),
                description.as_ptr(),
                description.as_ptr(),
                ptr::null(),
                0,
                &raw mut sid,
            )
        };
        let result = if result == hresult_from_win32(ERROR_ALREADY_EXISTS) {
            // SAFETY: as above.
            unsafe { DeriveAppContainerSidFromAppContainerName(name.as_ptr(), &raw mut sid) }
        } else {
            result
        };

        if result < 0 {
            return Err(io::Error::from_raw_os_error(result));
        }

        Ok(Self { sid })
    }

    /// The profile's folder, `%LOCALAPPDATA%\Packages\<name>\AC`.
    pub fn folder(&self) -> io::Result<PathBuf> {
        // SAFETY: the returned strings are copied before they are freed.
        unsafe {
            let mut sid_text = ptr::null_mut();

            if ConvertSidToStringSidW(self.sid, &raw mut sid_text) == 0 {
                return Err(io::Error::last_os_error());
            }

            let mut folder = ptr::null_mut();
            let result = GetAppContainerFolderPath(sid_text, &raw mut folder);

            LocalFree(sid_text.cast());

            if result < 0 {
                return Err(io::Error::from_raw_os_error(result));
            }

            let path = PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(
                folder,
                length(folder),
            )));

            CoTaskMemFree(folder.cast());

            Ok(path)
        }
    }

    /// Lets the AppContainer read and run what is in `folder`.
    pub fn grant_read(&self, folder: &Path) -> io::Result<()> {
        let path = wide(folder.as_os_str());

        // SAFETY: every pointer is valid for its call; the returned lists and descriptor are freed.
        unsafe {
            let mut list: *mut ACL = ptr::null_mut();
            let mut descriptor: PSECURITY_DESCRIPTOR = ptr::null_mut();
            let result = GetNamedSecurityInfoW(
                path.as_ptr(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                ptr::null_mut(),
                ptr::null_mut(),
                &raw mut list,
                ptr::null_mut(),
                &raw mut descriptor,
            );

            if result != ERROR_SUCCESS {
                return Err(io::Error::from_raw_os_error(result.cast_signed()));
            }

            let access = EXPLICIT_ACCESS_W {
                grfAccessPermissions: FILE_GENERIC_READ | FILE_GENERIC_EXECUTE,
                grfAccessMode: GRANT_ACCESS,
                grfInheritance: SUB_CONTAINERS_AND_OBJECTS_INHERIT,
                Trustee: TRUSTEE_W {
                    pMultipleTrustee: ptr::null_mut(),
                    MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
                    TrusteeForm: TRUSTEE_IS_SID,
                    TrusteeType: TRUSTEE_IS_WELL_KNOWN_GROUP,
                    ptstrName: self.sid.cast(),
                },
            };
            let mut new_list: *mut ACL = ptr::null_mut();
            let mut result = SetEntriesInAclW(1, &raw const access, list, &raw mut new_list);

            if result == ERROR_SUCCESS {
                result = SetNamedSecurityInfoW(
                    path.as_ptr(),
                    SE_FILE_OBJECT,
                    DACL_SECURITY_INFORMATION,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    new_list,
                    ptr::null(),
                );

                LocalFree(new_list.cast());
            }

            LocalFree(descriptor);

            if result == ERROR_SUCCESS {
                Ok(())
            } else {
                Err(io::Error::from_raw_os_error(result.cast_signed()))
            }
        }
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        // SAFETY: the SID came from the profile functions, which allocate it for FreeSid.
        unsafe { FreeSid(self.sid) };
    }
}
