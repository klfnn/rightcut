//! Win11 top-level context menu entry: an IExplorerCommand that launches rightcut.exe.
//! Loaded by the sparse package (AppxManifest.xml) through a COM surrogate (dllhost.exe).
#![allow(non_snake_case)]

use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::core::*;

// must match AppxManifest.xml
const CLSID: GUID = GUID::from_u128(0x090e18ea_35fc_4993_b271_ab7859577ac4);

/// rightcut.exe sits next to this DLL (the package's install folder)
fn exe() -> String {
    use windows::Win32::System::LibraryLoader::*;
    let mut m = HMODULE::default();
    let mut buf = [0u16; 1024];
    unsafe {
        let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
        let _ = GetModuleHandleExW(flags, PCWSTR(exe as *const () as *const u16), &mut m);
        let n = GetModuleFileNameW(Some(m), &mut buf) as usize;
        let dll = std::path::PathBuf::from(String::from_utf16_lossy(&buf[..n]));
        dll.with_file_name("rightcut.exe").to_string_lossy().into_owned()
    }
}

/// first language in Settings > Time & language > Language order (what the user picked), else the display language
fn korean() -> bool {
    use windows::System::UserProfile::GlobalizationPreferences;
    GlobalizationPreferences::Languages()
        .and_then(|l| l.GetAt(0))
        .map(|s| String::from_utf16_lossy(&s).to_ascii_lowercase().starts_with("ko"))
        .unwrap_or_else(|_| (unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() } & 0x3ff) == 0x12)
}

#[implement(IExplorerCommand)]
struct Cmd;

impl IExplorerCommand_Impl for Cmd_Impl {
    fn GetTitle(&self, _: Ref<IShellItemArray>) -> Result<PWSTR> {
        unsafe { if korean() { SHStrDupW(w!("영상 자르기")) } else { SHStrDupW(w!("Trim video")) } }
    }
    fn GetIcon(&self, _: Ref<IShellItemArray>) -> Result<PWSTR> {
        unsafe { SHStrDupW(&HSTRING::from(exe())) }
    }
    fn GetToolTip(&self, _: Ref<IShellItemArray>) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }
    fn GetCanonicalName(&self) -> Result<GUID> {
        Ok(CLSID)
    }
    fn GetState(&self, _: Ref<IShellItemArray>, _: BOOL) -> Result<u32> {
        Ok(ECS_ENABLED.0 as u32)
    }
    fn Invoke(&self, items: Ref<IShellItemArray>, _: Ref<IBindCtx>) -> Result<()> {
        let items = items.ok()?;
        unsafe {
            for i in 0..items.GetCount()? {
                let p = items.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
                let path = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as *const c_void));
                let _ = std::process::Command::new(exe()).arg(path).creation_flags(0x0800_0000).spawn();
            }
        }
        Ok(())
    }
    fn GetFlags(&self) -> Result<u32> {
        Ok(ECF_DEFAULT.0 as u32)
    }
    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> {
        Err(E_NOTIMPL.into())
    }
}

#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(&self, outer: Ref<IUnknown>, iid: *const GUID, obj: *mut *mut c_void) -> Result<()> {
        unsafe { *obj = std::ptr::null_mut() };
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let unk: IUnknown = Cmd.into();
        unsafe { unk.query(iid, obj).ok() }
    }
    fn LockServer(&self, _: BOOL) -> Result<()> {
        Ok(())
    }
}

#[unsafe(no_mangle)]
extern "system" fn DllGetClassObject(clsid: *const GUID, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    unsafe {
        *out = std::ptr::null_mut();
        if *clsid != CLSID {
            return CLASS_E_CLASSNOTAVAILABLE;
        }
        let f: IClassFactory = Factory.into();
        f.query(iid, out)
    }
}

#[unsafe(no_mangle)]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE // ponytail: never unload; dllhost lifetime is short anyway
}
