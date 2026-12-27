//! What works differently in the copy from the Microsoft Store. Windows runs it as a package: the Store updates it,
//! and it starts with Windows through the startup task in `store/AppxManifest.xml` instead of the registry.

#[cfg(windows)]
mod windows {
    use std::ptr::null_mut;
    use windows::{
        core::{h, Result},
        ApplicationModel::{Activation::ActivationKind, AppInstance, StartupTask, StartupTaskState},
    };
    use windows_sys::Win32::{Foundation::APPMODEL_ERROR_NO_PACKAGE, Storage::Packaging::Appx::GetCurrentPackageFullName};

    pub fn is_packaged() -> bool {
        let mut length = 0;
        // SAFETY: with a length of zero, Windows only reports whether there is a package.
        unsafe { GetCurrentPackageFullName(&mut length, null_mut()) != APPMODEL_ERROR_NO_PACKAGE }
    }

    pub fn opened_by_startup_task() -> bool {
        is_packaged()
            && AppInstance::GetActivatedEventArgs()
                .and_then(|event| event.Kind())
                .is_ok_and(|kind| kind == ActivationKind::StartupTask)
    }

    fn startup_task() -> Result<StartupTask> {
        StartupTask::GetAsync(h!("bongodex-startup"))?.join()
    }

    pub fn startup_task_is_on() -> bool {
        startup_task()
            .and_then(|task| task.State())
            .is_ok_and(|state| matches!(state, StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy))
    }

    /// Windows keeps the task off if the person turned it off in its startup settings.
    pub fn enable_startup_task() {
        if let Err(error) = startup_task().and_then(|task| task.RequestEnableAsync()?.join()) {
            eprintln!("the app will not open with Windows: {error}");
        }
    }
}

#[cfg(windows)]
pub use windows::{enable_startup_task, is_packaged, opened_by_startup_task, startup_task_is_on};

#[cfg(not(windows))]
pub fn is_packaged() -> bool {
    false
}

#[cfg(not(windows))]
pub fn opened_by_startup_task() -> bool {
    false
}
