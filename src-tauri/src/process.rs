//! Lancement des moteurs. Chaque processus vit dans un « job » Windows : l'arrêter, ou fermer
//! l'app, arrête aussi tout ce qu'il a lancé (Deno, FFmpeg). Rien ne reste derrière.

use std::{
    ffi::c_void,
    io,
    os::windows::{io::AsRawHandle, process::CommandExt},
    process::{Child, Command, Stdio},
    ptr,
};

use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject, TerminateJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    },
};

/// Empêche Windows d'ouvrir une console pour chaque programme lancé.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Une conversion laisse la priorité aux autres programmes : le PC reste fluide.
const BELOW_NORMAL_PRIORITY: u32 = 0x0000_4000;

pub fn hidden(command: &mut Command) -> &mut Command {
    command.creation_flags(CREATE_NO_WINDOW)
}

/// Permet d'arrêter le processus et ses enfants depuis un autre fil.
pub struct JobHandle(HANDLE);

// Un identifiant d'objet Windows est utilisable depuis n'importe quel fil.
unsafe impl Send for JobHandle {}
unsafe impl Sync for JobHandle {}

impl JobHandle {
    fn new() -> io::Result<Self> {
        // SAFETY : paramètres nuls autorisés, retour vérifié.
        let handle = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let job = Self(handle);
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY : la structure et sa taille correspondent à la classe demandée.
        let ok = unsafe {
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                ptr::from_ref(&info).cast::<c_void>(),
                size_of_val(&info) as u32,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(job)
    }

    pub fn kill(&self) {
        // SAFETY : l'identifiant reste valide jusqu'au Drop.
        unsafe { TerminateJobObject(self.0, 1) };
    }
}

impl Drop for JobHandle {
    fn drop(&mut self) {
        // SAFETY : fermé une seule fois, ici.
        unsafe { CloseHandle(self.0) };
    }
}

/// Lance la commande sans fenêtre, sorties redirigées. `discreet` : en priorité réduite.
pub fn spawn(command: &mut Command, discreet: bool) -> io::Result<(Child, JobHandle)> {
    let job = JobHandle::new()?;
    let priority = if discreet { BELOW_NORMAL_PRIORITY } else { 0 };
    let mut child =
        command.creation_flags(CREATE_NO_WINDOW | priority).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    // SAFETY : les deux identifiants sont ouverts et valides.
    if unsafe { AssignProcessToJobObject(job.0, child.as_raw_handle()) } == 0 {
        let error = io::Error::last_os_error();
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }
    Ok((child, job))
}
