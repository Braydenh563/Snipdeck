//! The COM server exports: a class factory for each of the two commands.

use std::ffi::c_void;

use snipdeck_platform::handover::SaveMode;
use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_POINTER, S_FALSE, S_OK,
};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};
use windows::Win32::UI::Shell::IExplorerCommand;
use windows::core::{BOOL, GUID, HRESULT, IUnknown, Interface, Ref, Result, implement};

use crate::command::Command;
use crate::{Alive, LIVE, guarded, guarded_hresult};

/// "Save contents to Snipdeck". The manifest names the same id (`packaging/msix/AppxManifest.xml`).
pub const SAVE_FILES: GUID = GUID::from_u128(0x6460_3790_d4e5_4503_bf37_1816_edc2_7c3c);
/// "Save path to Snipdeck".
pub const SAVE_PATH: GUID = GUID::from_u128(0x9f28_a9af_69aa_4136_9756_85db_011c_47af);

/// Makes the command of one class.
#[implement(IClassFactory)]
struct Factory {
    mode: SaveMode,
    id: GUID,
    _alive: Alive,
}

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<'_, IUnknown>,
        iid: *const GUID,
        object: *mut *mut c_void,
    ) -> Result<()> {
        guarded(|| {
            if iid.is_null() || object.is_null() {
                return Err(E_POINTER.into());
            }
            if !outer.is_null() {
                return Err(CLASS_E_NOAGGREGATION.into());
            }
            let command: IExplorerCommand = Command {
                mode: self.mode,
                id: self.id,
                _alive: Alive::new(),
            }
            .into();
            // SAFETY: both pointers were checked; `query` writes an interface pointer or leaves null.
            unsafe { command.query(iid, object).ok() }
        })
    }

    fn LockServer(&self, lock: BOOL) -> Result<()> {
        guarded(|| {
            LIVE.lock(lock.as_bool());
            Ok(())
        })
    }
}

/// COM asks the DLL for the class factory of a class id.
///
/// # Safety
///
/// Called by COM with valid pointers (or null, which is refused).
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllGetClassObject(
    class: *const GUID,
    iid: *const GUID,
    object: *mut *mut c_void,
) -> HRESULT {
    guarded_hresult(|| {
        if class.is_null() || iid.is_null() || object.is_null() {
            return E_POINTER;
        }
        // SAFETY: checked above; COM passes valid ids.
        let (class, object_ref) = unsafe { (*class, &mut *object) };
        *object_ref = std::ptr::null_mut();
        let (mode, id) = if class == SAVE_FILES {
            (SaveMode::Files, SAVE_FILES)
        } else if class == SAVE_PATH {
            (SaveMode::Paths, SAVE_PATH)
        } else {
            return CLASS_E_CLASSNOTAVAILABLE;
        };
        let factory: IClassFactory = Factory {
            mode,
            id,
            _alive: Alive::new(),
        }
        .into();
        // SAFETY: `iid` and `object` were checked.
        unsafe { factory.query(iid, object) }
    })
}

/// `S_OK` when no factory or command is alive and no client holds `LockServer`, so the surrogate
/// can end; `S_FALSE` while any is.
#[unsafe(no_mangle)]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    guarded_hresult(|| if LIVE.can_unload() { S_OK } else { S_FALSE })
}
