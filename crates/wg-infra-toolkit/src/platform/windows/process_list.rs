//! Processus de la session Windows courante. Ceux des autres sessions (services, autres utilisateurs) ne
//! sont jamais listés : ils ne sont pas des applications de l'utilisateur.

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
};

use wg_domain::errors::DomainError;

pub struct ProcessEntry {
    pub pid: u32,
    pub parent_pid: u32,
    pub name: String,
}

/// Handle de processus fermé automatiquement.
pub struct OwnedProcess(HANDLE);

impl OwnedProcess {
    pub fn raw(&self) -> HANDLE {
        self.0
    }
}

impl Drop for OwnedProcess {
    fn drop(&mut self) {
        // SAFETY : handle obtenu d'une ouverture réussie, possédé et fermé une seule fois.
        unsafe { CloseHandle(self.0) };
    }
}

pub fn open_process(pid: u32, access: u32) -> std::io::Result<OwnedProcess> {
    // SAFETY : appel sans pointeur ; un PID invalide renvoie un handle nul.
    let handle = unsafe { OpenProcess(access, 0, pid) };
    if handle.is_null() {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(OwnedProcess(handle))
    }
}

pub fn executable_path(process: &OwnedProcess) -> Option<String> {
    let mut buffer = [0_u16; 1024];
    let mut length = buffer.len() as u32;
    // SAFETY : `length` contient la capacité du tampon, la fonction y écrit la longueur utilisée.
    let success = unsafe {
        QueryFullProcessImageNameW(
            process.raw(),
            PROCESS_NAME_WIN32,
            buffer.as_mut_ptr(),
            &mut length,
        )
    };
    (success != 0).then(|| String::from_utf16_lossy(&buffer[..length as usize]))
}

pub fn session_processes() -> Result<Vec<ProcessEntry>, DomainError> {
    let current_session = session_of(std::process::id());
    // SAFETY : instantané de tous les processus, sans pointeur.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Err(DomainError::CommandFailed {
            command: "liste des processus".to_string(),
            message: std::io::Error::last_os_error().to_string(),
        });
    }
    let snapshot = OwnedProcess(snapshot);

    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        // SAFETY : structure de nombres et de tableaux de nombres, représentation nulle valide.
        ..unsafe { std::mem::zeroed() }
    };
    let mut processes = Vec::new();
    // SAFETY : `snapshot` est valide et `entry.dwSize` contient la taille de la structure.
    let mut more = unsafe { Process32FirstW(snapshot.raw(), &mut entry) } != 0;
    while more {
        let pid = entry.th32ProcessID;
        if pid != 0 && session_of(pid) == current_session {
            let length = entry
                .szExeFile
                .iter()
                .position(|&unit| unit == 0)
                .unwrap_or(entry.szExeFile.len());
            processes.push(ProcessEntry {
                pid,
                parent_pid: entry.th32ParentProcessID,
                name: String::from_utf16_lossy(&entry.szExeFile[..length]),
            });
        }
        // SAFETY : mêmes garanties que le premier appel.
        more = unsafe { Process32NextW(snapshot.raw(), &mut entry) } != 0;
    }
    Ok(processes)
}

fn session_of(pid: u32) -> Option<u32> {
    let mut session = 0_u32;
    // SAFETY : `session` est valide en écriture.
    (unsafe { ProcessIdToSessionId(pid, &mut session) } != 0).then_some(session)
}
